use anyhow::{Result, anyhow, bail};
use time::OffsetDateTime;

use crate::model::{ActivePlan, GameState, Mission, MissionStatus};

use super::{refresh_missions_progress, settle_due_plan};

pub(crate) fn ensure_runtime_content(state: &mut GameState) {
    super::crew::ensure_runtime_content(state);
    super::contracts::ensure_contracts(state);
    super::clamp_resources_to_capacity(state);
    if state.last_tick_at.is_none() {
        state.last_tick_at = Some(real_now_ts());
    }
    let game_now = game_now_ts(state);
    if let Some(plan) = state.active_plan.as_mut() {
        if plan.last_processed_at == 0 {
            plan.last_processed_at = plan.started_at.max(game_now);
        }
    }
}

pub(crate) fn set_time_scale(state: &mut GameState, raw: &str) -> Result<String> {
    if !state.dev_mode {
        bail!("当前不是开发模式，无法调整时间倍率");
    }

    sync_virtual_clock(state);
    let scale = parse_time_scale(raw)?;
    state.time_scale = scale;
    state.last_tick_at = Some(real_now_ts());
    Ok(format!(
        "开发模式时间倍率已设置为 {}。前台任务和后台计划都会按该倍率推进。",
        time_scale_label(scale)
    ))
}

pub(crate) fn tick_time(state: &mut GameState, raw: &str) -> Result<String> {
    if !state.dev_mode {
        bail!("当前不是开发模式，无法手动推进时间");
    }

    sync_virtual_clock(state);
    let seconds = parse_tick_duration(raw)?;
    state.time_offset_secs += seconds;
    let updates = advance_time(state);

    if updates.is_empty() {
        Ok(format!(
            "已手动推进游戏时间 {}，当前没有新的结算。",
            format_duration(seconds)
        ))
    } else {
        Ok(format!(
            "已手动推进游戏时间 {}。\n{}",
            format_duration(seconds),
            updates.join("\n")
        ))
    }
}

pub(crate) fn settle_offline_progress(state: &mut GameState) -> Option<String> {
    let had_offline_gap = state
        .last_exit_at
        .is_some_and(|last_exit| real_now_ts().saturating_sub(last_exit) > 0);
    let updates = advance_time(state);
    if had_offline_gap && !updates.is_empty() {
        Some(format!("== 离线结算 ==\n{}", updates.join("\n")))
    } else {
        None
    }
}

pub(crate) fn advance_time(state: &mut GameState) -> Vec<String> {
    advance_time_with_options(state, true)
}

pub(crate) fn advance_time_quiet(state: &mut GameState) -> Vec<String> {
    advance_time_with_options(state, false)
}

fn advance_time_with_options(
    state: &mut GameState,
    include_background_summary: bool,
) -> Vec<String> {
    sync_virtual_clock(state);
    let mut updates = refresh_missions_progress(state);
    if let Some(summary) = settle_due_plan(state, include_background_summary) {
        updates.push(summary);
    }
    updates
}

pub(crate) fn sync_virtual_clock(state: &mut GameState) {
    let now = real_now_ts();
    let Some(last_tick) = state.last_tick_at else {
        state.last_tick_at = Some(now);
        return;
    };

    let elapsed = now.saturating_sub(last_tick);
    if elapsed <= 0 {
        state.last_tick_at = Some(now);
        return;
    }

    let scale = if state.dev_mode {
        i64::from(state.time_scale.max(1))
    } else {
        1
    };
    state.time_offset_secs += elapsed * (scale - 1);
    state.last_tick_at = Some(now);
}

pub(crate) fn mission_is_due_at(mission: &Mission, now: i64) -> bool {
    mission
        .accepted_at
        .is_some_and(|accepted_at| now >= accepted_at + i64::from(mission.duration_hours) * 3600)
}

pub(crate) fn mission_remaining_secs(state: &GameState, mission: &Mission) -> i64 {
    match mission.accepted_at {
        Some(accepted_at) => {
            (accepted_at + i64::from(mission.duration_hours) * 3600 - game_now_ts(state)).max(0)
        }
        None => i64::from(mission.duration_hours) * 3600,
    }
}

pub(crate) fn mission_remaining_text(state: &GameState, mission: &Mission) -> String {
    if mission.status == MissionStatus::ReadyToTurnIn {
        "兼容结算中".to_string()
    } else {
        format_duration(mission_remaining_secs(state, mission))
    }
}

pub(crate) fn mission_timing_suffix(state: &GameState, mission: &Mission) -> String {
    match mission.status {
        MissionStatus::Accepted => format!(" | 剩余 {}", mission_remaining_text(state, mission)),
        MissionStatus::ReadyToTurnIn => " | 等待兼容结算".to_string(),
        _ => String::new(),
    }
}

pub(crate) fn mission_brief_line(state: &GameState, mission: &Mission) -> String {
    format!(
        "#{} {}{}",
        mission.id,
        mission.title,
        mission_timing_suffix(state, mission)
    )
}

pub(crate) fn plan_next_tick_at(plan: &ActivePlan) -> i64 {
    plan.last_processed_at + super::BACKGROUND_TICK_SECS
}

pub(crate) fn format_duration(seconds: i64) -> String {
    let hours = seconds / 3600;
    let minutes = (seconds % 3600) / 60;
    if hours > 0 && minutes > 0 {
        format!("{hours}h {minutes}m")
    } else if hours > 0 {
        format!("{hours}h")
    } else {
        format!("{}m", minutes.max(1))
    }
}

fn parse_time_scale(raw: &str) -> Result<u32> {
    let normalized = raw.trim().trim_end_matches('x');
    let scale = normalized
        .parse::<u32>()
        .map_err(|_| anyhow!("时间倍率格式错误，示例：speed 60x"))?;
    if !matches!(scale, 1 | 10 | 60 | 600 | 3600) {
        bail!("时间倍率只支持 1x / 10x / 60x / 600x / 3600x");
    }
    Ok(scale)
}

fn parse_tick_duration(raw: &str) -> Result<i64> {
    let trimmed = raw.trim();
    let (value, unit) = if let Some(value) = trimmed.strip_suffix('s') {
        (value, 1)
    } else if let Some(value) = trimmed.strip_suffix('m') {
        (value, 60)
    } else if let Some(value) = trimmed.strip_suffix('h') {
        (value, 3600)
    } else {
        bail!("时间格式必须是类似 30s / 10m / 2h");
    };

    let amount = value
        .parse::<i64>()
        .map_err(|_| anyhow!("时间格式错误，示例：tick 10m"))?;
    if !(1..=86_400).contains(&amount) {
        bail!("tick 数值必须在 1 到 86400 之间");
    }
    Ok(amount * unit)
}

pub(crate) fn time_scale_label(scale: u32) -> String {
    format!("{scale}x")
}

pub(crate) fn real_now_ts() -> i64 {
    OffsetDateTime::now_utc().unix_timestamp()
}

pub(crate) fn game_now_ts(state: &GameState) -> i64 {
    real_now_ts() + state.time_offset_secs
}
