use anyhow::{Result, bail};
use rand::Rng;

use crate::model::{ActivePlan, EventKind, Faction, GameState, PlanKind};

pub(crate) fn set_plan(
    state: &mut GameState,
    kind: &str,
    _duration: Option<&str>,
) -> Result<String> {
    let parsed_kind = super::parse_plan_kind(kind)?;
    let (fuel_cost, supplies_cost) = super::continuous_plan_start_cost(state, parsed_kind);
    super::ensure_resources(state, fuel_cost, supplies_cost)?;
    super::apply_resource_delta(state, -fuel_cost, -supplies_cost);

    let now = super::game_now_ts(state);
    state.active_plan = Some(ActivePlan {
        kind: parsed_kind,
        started_at: now,
        last_processed_at: now,
        total_ticks: 0,
        total_credits: 0,
    });

    Ok(format!(
        "已启动后台工作：{}。启动成本 燃料 {} / 补给 {}，之后会按 {} 时间片持续结算。",
        parsed_kind.label(),
        fuel_cost,
        supplies_cost,
        super::format_duration(super::BACKGROUND_TICK_SECS)
    ))
}

pub(crate) fn clear_plan(state: &mut GameState) -> Result<String> {
    if state.active_plan.take().is_some() {
        Ok("已停止当前后台工作。".to_string())
    } else {
        bail!("当前没有后台工作");
    }
}

pub(crate) fn settle_due_plan(state: &mut GameState, include_summary: bool) -> Option<String> {
    let snapshot = state.active_plan.clone()?;
    let now = super::game_now_ts(state);
    let due_ticks =
        ((now - snapshot.last_processed_at).max(0) / super::BACKGROUND_TICK_SECS) as u64;
    if due_ticks == 0 {
        return None;
    }

    let mut total_credits = 0;
    let mut total_damage = 0;
    let mut trade_rep_delta = 0;
    let mut federation_rep_delta = 0;
    let mut training_ticks = 0u64;
    let mut rng = rand::rng();

    for tick in 1..=due_ticks {
        let absolute_tick = snapshot.total_ticks + tick;
        match snapshot.kind {
            PlanKind::Trade => {
                total_credits += 12 + i32::from(state.research.logistics) * 2;
                if absolute_tick % 5 == 0 {
                    super::adjust_reputation(state, Faction::TradeUnion, 1);
                    trade_rep_delta += 1;
                }
            }
            PlanKind::Patrol => {
                total_credits += 8;
                if absolute_tick % 5 == 0 {
                    super::adjust_reputation(state, Faction::Federation, 1);
                    federation_rep_delta += 1;
                }
            }
            PlanKind::Salvage => {
                total_credits += 14;
                if rng.random_range(0..100) < 6 {
                    total_damage += 1;
                }
            }
            PlanKind::Training => {
                training_ticks += 1;
                if absolute_tick % 5 == 0 {
                    super::apply_training(state, 1);
                }
            }
            PlanKind::OddJob => {
                total_credits += 4 + i32::from(state.research.logistics);
            }
            PlanKind::PatchHull => {
                if state.ship.hull < state.ship.max_hull && absolute_tick % 2 == 0 {
                    state.ship.hull = (state.ship.hull + 1).min(state.ship.max_hull);
                }
            }
            PlanKind::Refuel => {
                if absolute_tick % 2 == 0 {
                    super::apply_resource_delta(state, 1, 0);
                }
            }
            PlanKind::Resupply => {
                if absolute_tick % 2 == 0 {
                    super::apply_resource_delta(state, 0, 1);
                }
            }
        }
    }

    if total_credits != 0 {
        state.player.credits += total_credits;
    }
    if total_damage != 0 {
        state.ship.hull = (state.ship.hull - total_damage).max(0);
    }

    let mut new_total_ticks = 0u64;
    let mut new_total_credits = 0i32;
    if let Some(plan) = state.active_plan.as_mut() {
        plan.last_processed_at += (due_ticks as i64) * super::BACKGROUND_TICK_SECS;
        plan.total_ticks += due_ticks;
        plan.total_credits += total_credits;
        new_total_ticks = plan.total_ticks;
        new_total_credits = plan.total_credits;
    }

    super::push_history(
        state,
        EventKind::OfflinePlan,
        format!("后台结算：{}", snapshot.kind.label()),
        total_credits,
        -total_damage,
        0,
        0,
        vec![],
    );

    if !include_summary {
        return None;
    }

    let mut parts = vec![format!("后台持续结算：{}", snapshot.kind.label())];
    parts.push(format!("本次 {} 个时间片", due_ticks));

    if let Some(summary) =
        format_plan_outcome_summary(snapshot.kind, total_credits, training_ticks, state)
    {
        parts.push(summary);
    }
    if total_damage != 0 {
        parts.push(format!("损伤 船体 -{total_damage}"));
    }
    if let Some(summary) = format_plan_reputation_summary(trade_rep_delta, federation_rep_delta) {
        parts.push(format!("声望 {summary}"));
    }
    parts.push(format!(
        "累计 {} / {}",
        new_total_ticks,
        format_plan_cumulative_summary(snapshot.kind, new_total_credits, state)
    ));

    Some(parts.join(" | "))
}

fn format_plan_outcome_summary(
    kind: PlanKind,
    total_credits: i32,
    training_ticks: u64,
    state: &GameState,
) -> Option<String> {
    match kind {
        PlanKind::Training if training_ticks > 0 => {
            Some(format!("训练推进 {training_ticks} 个时间片"))
        }
        PlanKind::PatchHull => Some(format!(
            "结果 船体 {}/{}",
            state.ship.hull, state.ship.max_hull
        )),
        PlanKind::Refuel => Some(format!("结果 燃料 {}", state.player.fuel)),
        PlanKind::Resupply => Some(format!("结果 补给 {}", state.player.supplies)),
        _ if total_credits != 0 => Some(format!("收益 {total_credits} cr")),
        _ => None,
    }
}

fn format_plan_reputation_summary(
    trade_rep_delta: i32,
    federation_rep_delta: i32,
) -> Option<String> {
    let mut notes = Vec::new();
    if trade_rep_delta != 0 {
        notes.push(format!("商盟 +{trade_rep_delta}"));
    }
    if federation_rep_delta != 0 {
        notes.push(format!("联邦 +{federation_rep_delta}"));
    }

    if notes.is_empty() {
        None
    } else {
        Some(notes.join("，"))
    }
}

fn format_plan_cumulative_summary(kind: PlanKind, total_credits: i32, state: &GameState) -> String {
    if matches!(kind, PlanKind::Training) {
        format!("训练后总技能 {}", super::crew_total_skill(state))
    } else if matches!(kind, PlanKind::PatchHull) {
        format!("船体 {}/{}", state.ship.hull, state.ship.max_hull)
    } else if matches!(kind, PlanKind::Refuel) {
        format!("燃料 {}", state.player.fuel)
    } else if matches!(kind, PlanKind::Resupply) {
        format!("补给 {}", state.player.supplies)
    } else {
        format!("{total_credits} cr")
    }
}
