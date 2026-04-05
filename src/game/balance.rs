use anyhow::{Result, bail};

use crate::model::{
    ActivePlan, EventKind, Faction, GameState, Loadout, MissionKind, PlanKind, ReputationChange,
};

pub(crate) const BASE_MISSION_SUCCESS: i32 = 32;
pub(crate) const MISSION_RISK_STEP: i32 = 5;
pub(crate) const MISSION_BOARD_SIZE: usize = 5;
pub(crate) const BACKGROUND_TICK_SECS: i64 = 60;

pub(crate) fn mission_board_tier(state: &GameState) -> u32 {
    let rep_bonus = state
        .reputations
        .iter()
        .filter(|rep| rep.value >= 12)
        .count() as u32;
    (state.ship.upgrade_tier + rep_bonus).clamp(1, 3)
}

pub(crate) fn max_fuel(state: &GameState) -> i32 {
    12 + state.ship.upgrade_tier as i32 * 4 + i32::from(state.research.propulsion) * 2
}

pub(crate) fn max_supplies(state: &GameState) -> i32 {
    10 + state.ship.upgrade_tier as i32 * 3 + i32::from(state.research.logistics) * 2
}

pub(crate) fn clamp_resources_to_capacity(state: &mut GameState) {
    state.player.fuel = state.player.fuel.clamp(0, max_fuel(state));
    state.player.supplies = state.player.supplies.clamp(0, max_supplies(state));
}

pub(crate) fn background_rate_text(state: &GameState, plan: &ActivePlan) -> String {
    match plan.kind {
        PlanKind::Trade => format!("{} cr/分", 12 + i32::from(state.research.logistics) * 2),
        PlanKind::Patrol => "8 cr/分".to_string(),
        PlanKind::Salvage => "14 cr/分".to_string(),
        PlanKind::Training => "每 5 分钟训练 1 轮".to_string(),
        PlanKind::OddJob => format!("{} cr/分", 4 + i32::from(state.research.logistics)),
        PlanKind::PatchHull => "每 2 分钟船体 +1".to_string(),
        PlanKind::Refuel => "每 2 分钟燃料 +1".to_string(),
        PlanKind::Resupply => "每 2 分钟补给 +1".to_string(),
    }
}

pub(crate) fn background_total_text(plan: &ActivePlan) -> String {
    match plan.kind {
        PlanKind::Training => format!("{} tick", plan.total_ticks),
        PlanKind::PatchHull | PlanKind::Refuel | PlanKind::Resupply => {
            format!("{} tick", plan.total_ticks)
        }
        _ => format!("{} cr", plan.total_credits),
    }
}

pub(crate) fn continuous_plan_start_cost(state: &GameState, kind: PlanKind) -> (i32, i32) {
    match kind {
        PlanKind::Trade => ((1 - i32::from(state.research.propulsion) / 2).max(0), 1),
        PlanKind::Patrol => (1, 1),
        PlanKind::Salvage => (1, 1),
        PlanKind::Training => (0, 1),
        PlanKind::OddJob | PlanKind::PatchHull | PlanKind::Refuel | PlanKind::Resupply => (0, 0),
    }
}

pub(crate) fn growth_hint_text(state: &GameState) -> String {
    if state.player.credits <= 0 {
        return "可执行：`plan oddjob` 先做一阵站内零工，避免经营完全停摆。".to_string();
    }
    if state.player.supplies <= 0 {
        return "可执行：`plan resupply` 先补几单位补给，再继续接任务或训练。".to_string();
    }
    if state.player.fuel <= 0 {
        return "可执行：`plan refuel` 先补燃料，避免任务和挑战全部卡住。".to_string();
    }
    if state.ship.hull < state.ship.max_hull {
        if state.player.credits < (state.ship.max_hull - state.ship.hull) * 2 {
            return "可执行：`plan patch` 先做应急修补，等周转开后再 `repair`。".to_string();
        }
        return "可执行：`repair` 修好飞船，再决定是 `train` 还是 `upgrade`。".to_string();
    }
    if state.player.credits >= 200 && state.ship.upgrade_tier < 3 {
        return "可执行：`upgrade` 提升飞船；如果想先降消耗，输入 `research propulsion`。"
            .to_string();
    }
    if state.player.credits >= 175 && state.research.propulsion == 0 {
        return "可执行：`research propulsion` 先把推进研发点起来，后面更省燃料。".to_string();
    }
    if state.player.credits >= 135 {
        return "可执行：`train` 提升现有船员，或输入 `recruits` 看有没有值得招募的人才。"
            .to_string();
    }
    if state.player.fuel <= 3 || state.player.supplies <= 3 {
        return "可执行：资源紧张时可先 `plan refuel` / `plan resupply`，有钱后再 `buy fuel` / `buy supplies` 提速。".to_string();
    }
    "可执行：继续 `missions` 接单赚钱，或启动 `plan trade`。".to_string()
}

pub(crate) fn research_summary(state: &GameState) -> String {
    format!(
        "推进 Lv{} / 后勤 Lv{} / 战术 Lv{}",
        state.research.propulsion, state.research.logistics, state.research.tactics
    )
}

pub(crate) fn research_label(field: &str) -> &'static str {
    match field {
        "propulsion" => "推进",
        "logistics" => "后勤",
        "tactics" => "战术",
        _ => "未知",
    }
}

pub(crate) fn research_level(state: &GameState, field: &str) -> u8 {
    match field {
        "propulsion" => state.research.propulsion,
        "logistics" => state.research.logistics,
        "tactics" => state.research.tactics,
        _ => 0,
    }
}

pub(crate) fn research_upgrade_cost(level: u8) -> (i32, i32) {
    (90 + i32::from(level) * 70, 1 + i32::from(level))
}

pub(crate) fn reputation_rank(value: i32) -> &'static str {
    match value {
        i if i <= -10 => "通缉",
        -9..=-1 => "可疑",
        0..=9 => "普通",
        10..=19 => "可靠",
        _ => "盟友",
    }
}

pub(crate) fn adjust_reputation(
    state: &mut GameState,
    faction: Faction,
    delta: i32,
) -> ReputationChange {
    if let Some(rep) = state
        .reputations
        .iter_mut()
        .find(|reputation| reputation.faction == faction)
    {
        rep.value += delta;
    }
    ReputationChange { faction, delta }
}

pub(crate) fn has_finished_any_mission(state: &GameState) -> bool {
    state.history.iter().any(|event| {
        matches!(
            event.kind,
            EventKind::MissionCompleted | EventKind::MissionFailed
        )
    })
}

pub(crate) fn crew_total_skill(state: &GameState) -> i32 {
    state.player.crew.iter().map(|member| member.skill).sum()
}

pub(crate) fn apply_training(state: &mut GameState, hours: i32) {
    let sessions = (hours.max(1) / 2).max(1) + i32::from(state.research.tactics);
    for member in &mut state.player.crew {
        member.skill += sessions;
    }
}

pub(crate) fn mission_resource_cost(state: &GameState, kind: &MissionKind) -> (i32, i32) {
    let (fuel, supplies) = match kind {
        MissionKind::Transport => (2, 1),
        MissionKind::Patrol => (2, 2),
        MissionKind::PirateHunt => (3, 2),
        MissionKind::Procurement => (2, 2),
    };
    apply_research_resource_discount(state, fuel, supplies)
}

pub(crate) fn mission_loadout_bonus(state: &GameState, kind: &MissionKind) -> i32 {
    match (state.ship.loadout, kind) {
        (Loadout::Combat, MissionKind::Patrol | MissionKind::PirateHunt) => 3,
        (Loadout::Cargo, MissionKind::Transport | MissionKind::Procurement) => 3,
        _ => 0,
    }
}

pub(crate) fn mission_loadout_reward_bonus(state: &GameState, kind: &MissionKind) -> i32 {
    match (state.ship.loadout, kind) {
        (Loadout::Combat, MissionKind::Patrol | MissionKind::PirateHunt) => 12,
        (Loadout::Cargo, MissionKind::Transport | MissionKind::Procurement) => 10,
        _ => 0,
    }
}

pub(crate) fn logistics_reward_bonus(state: &GameState, kind: &MissionKind) -> i32 {
    match kind {
        MissionKind::Transport | MissionKind::Procurement => {
            i32::from(state.research.logistics) * 6
        }
        _ => 0,
    }
}

pub(crate) fn challenge_resource_cost(state: &GameState, kind: &str) -> Result<(i32, i32)> {
    let base = match kind {
        "pirate" => (3, 2),
        "smuggle" => (2, 2),
        _ => bail!("挑战类型只支持 pirate 或 smuggle"),
    };
    Ok(apply_research_resource_discount(state, base.0, base.1))
}

pub(crate) fn challenge_loadout_bonus(state: &GameState, kind: &str) -> i32 {
    match (state.ship.loadout, kind) {
        (Loadout::Combat, "pirate") => 3,
        (Loadout::Cargo, "smuggle") => 3,
        _ => 0,
    }
}

pub(crate) fn challenge_research_bonus(state: &GameState, kind: &str) -> i32 {
    match kind {
        "pirate" | "smuggle" => i32::from(state.research.tactics) * 2,
        _ => 0,
    }
}

pub(crate) fn apply_research_resource_discount(
    state: &GameState,
    fuel_cost: i32,
    supplies_cost: i32,
) -> (i32, i32) {
    let reduced_fuel = (fuel_cost - i32::from(state.research.propulsion)).max(0);
    let reduced_supplies = (supplies_cost - i32::from(state.research.logistics)).max(0);
    (reduced_fuel, reduced_supplies)
}

pub(crate) fn ensure_resources(
    state: &GameState,
    fuel_cost: i32,
    supplies_cost: i32,
) -> Result<()> {
    if state.player.fuel < fuel_cost {
        bail!("燃料不足，需要 {fuel_cost}，当前只有 {}", state.player.fuel);
    }
    if state.player.supplies < supplies_cost {
        bail!(
            "补给不足，需要 {supplies_cost}，当前只有 {}",
            state.player.supplies
        );
    }
    Ok(())
}

pub(crate) fn apply_resource_delta(state: &mut GameState, fuel_delta: i32, supplies_delta: i32) {
    state.player.fuel = (state.player.fuel + fuel_delta).clamp(0, max_fuel(state));
    state.player.supplies = (state.player.supplies + supplies_delta).clamp(0, max_supplies(state));
}
