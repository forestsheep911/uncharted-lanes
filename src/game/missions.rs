use anyhow::{Result, bail};
use rand::Rng;

use crate::model::{EventKind, Faction, GameState, MissionKind, MissionStatus};

pub(crate) fn refill_missions(state: &mut GameState) {
    if super::should_offer_starter_mission(state)
        && !state
            .missions
            .iter()
            .any(|mission| mission.status == MissionStatus::Available && mission.risk <= 1)
    {
        state
            .missions
            .push(super::starter_mission(state.next_mission_id));
        state.next_mission_id += 1;
    }

    let available_count = state
        .missions
        .iter()
        .filter(|mission| mission.status == MissionStatus::Available)
        .count();

    if available_count >= super::MISSION_BOARD_SIZE {
        return;
    }

    let missing = super::MISSION_BOARD_SIZE - available_count;
    let board =
        super::generate_mission_board(state.next_mission_id, super::mission_board_tier(state));
    let mut added = 0usize;
    for mission in board {
        if added >= missing {
            break;
        }
        if state.missions.iter().any(|existing| {
            existing.status == MissionStatus::Available && existing.kind as u8 == mission.kind as u8
        }) && available_count + added >= 3
        {
            continue;
        }
        state.missions.push(mission);
        state.next_mission_id += 1;
        added += 1;
    }

    while state
        .missions
        .iter()
        .filter(|mission| mission.status == MissionStatus::Available)
        .count()
        < super::MISSION_BOARD_SIZE
    {
        state.missions.push(super::generate_mission(
            state.next_mission_id,
            super::mission_board_tier(state),
        ));
        state.next_mission_id += 1;
    }
}

pub(crate) fn refresh_available_missions(state: &mut GameState) {
    state
        .missions
        .retain(|mission| mission.status != MissionStatus::Available);
    refill_missions(state);
}

pub(crate) fn accept_mission(state: &mut GameState, mission_id: u32) -> Result<String> {
    if state.missions.iter().any(|mission| {
        matches!(
            mission.status,
            MissionStatus::Accepted | MissionStatus::ReadyToTurnIn
        )
    }) {
        bail!("当前已有前台任务进行中或待结算，请先完成当前任务");
    }

    let current_game_time = super::game_now_ts(state);
    let Some(index) = state
        .missions
        .iter()
        .position(|mission| mission.id == mission_id)
    else {
        bail!("找不到任务 #{mission_id}");
    };

    let mission = state.missions[index].clone();
    if mission.status != MissionStatus::Available {
        bail!("任务 #{mission_id} 当前不可接");
    }

    let (fuel_cost, supplies_cost) = super::mission_resource_cost(state, &mission.kind);
    super::ensure_resources(state, fuel_cost, supplies_cost)?;
    super::apply_resource_delta(state, -fuel_cost, -supplies_cost);
    state.missions[index].status = MissionStatus::Accepted;
    state.missions[index].accepted_at = Some(current_game_time);
    Ok(format!(
        "已接下任务 #{}：{}\n燃料 {} / 补给 {} 已预扣，预计耗时 {}。这趟活会在到时后自动结算，或输入 `next` 看接下来该怎么走。",
        mission.id,
        mission.title,
        fuel_cost,
        supplies_cost,
        super::format_duration(i64::from(mission.duration_hours) * 3600)
    ))
}

pub(crate) fn complete_mission(state: &mut GameState, mission_id: u32) -> Result<String> {
    let Some(index) = state
        .missions
        .iter()
        .position(|mission| mission.id == mission_id)
    else {
        bail!("找不到任务 #{mission_id}");
    };

    let mission = state.missions[index].clone();
    if mission.status == MissionStatus::Accepted {
        bail!(
            "任务 #{mission_id} 仍在执行中，剩余 {}。现在会在到时后自动结算，无需手动 complete。",
            super::mission_remaining_text(state, &mission)
        );
    }
    if mission.status != MissionStatus::ReadyToTurnIn {
        bail!("任务 #{mission_id} 当前不需要手动结算");
    }
    let summary = resolve_mission(state, index);
    Ok(format!("{summary}\n下一步建议：输入 `next` 查看当前推荐。"))
}

pub(crate) fn refresh_missions_progress(state: &mut GameState) -> Vec<String> {
    let mut updates = Vec::new();
    let now = super::game_now_ts(state);
    let due_ids: Vec<u32> = state
        .missions
        .iter()
        .filter(|mission| {
            matches!(
                mission.status,
                MissionStatus::Accepted | MissionStatus::ReadyToTurnIn
            ) && super::mission_is_due_at(mission, now)
        })
        .map(|mission| mission.id)
        .collect();

    for mission_id in due_ids {
        if let Some(index) = state
            .missions
            .iter()
            .position(|mission| mission.id == mission_id)
        {
            updates.push(resolve_mission(state, index));
        }
    }
    updates
}

pub(crate) fn resolve_mission(state: &mut GameState, index: usize) -> String {
    let mission = state.missions[index].clone();
    let (fuel_cost, supplies_cost) = super::mission_resource_cost(state, &mission.kind);

    let mut rng = rand::rng();
    let ship_power = state.ship.firepower + state.ship.engine + state.player.crew.len() as i32;
    let crew_bonus = super::crew_total_skill(state) / 2;
    let tutorial_bonus = if super::should_offer_starter_mission(state) {
        18
    } else {
        0
    };
    let success_roll: i32 = rng.random_range(0..100)
        + ship_power
        + crew_bonus
        + super::mission_loadout_bonus(state, &mission.kind)
        + tutorial_bonus;
    let threshold =
        super::BASE_MISSION_SUCCESS + i32::from(mission.risk) * super::MISSION_RISK_STEP;

    let summary = if success_roll >= threshold {
        let final_reward = mission.reward
            + super::mission_loadout_reward_bonus(state, &mission.kind)
            + super::logistics_reward_bonus(state, &mission.kind);
        let contract = super::contracts::contract_bonus_for_mission(state, &mission).cloned();
        let contract_bonus = contract.as_ref().map_or(0, |item| item.bonus_credits);
        state.player.credits += final_reward + contract_bonus;
        let mut rep_changes = vec![super::adjust_reputation(state, mission.faction, 2)];
        let mut contract_note = String::new();
        if let Some(contract) = contract {
            rep_changes.push(super::adjust_reputation(
                state,
                contract.faction,
                contract.bonus_reputation,
            ));
            contract_note = format!(
                " 触发{}委托，加发 {} cr，声望 +{}。",
                contract.faction.label(),
                contract.bonus_credits,
                contract.bonus_reputation
            );
        }
        if matches!(mission.kind, MissionKind::PirateHunt) {
            rep_changes.push(super::adjust_reputation(state, Faction::BlackMarket, -1));
        } else if matches!(mission.kind, MissionKind::Transport) {
            rep_changes.push(super::adjust_reputation(state, Faction::FringeStation, 1));
        } else if matches!(mission.kind, MissionKind::Procurement) {
            rep_changes.push(super::adjust_reputation(state, Faction::TradeUnion, 1));
        }
        state.missions[index].status = MissionStatus::Completed;
        state.missions[index].accepted_at = None;
        super::push_history(
            state,
            EventKind::MissionCompleted,
            format!("完成任务：{}", mission.title),
            final_reward + contract_bonus,
            0,
            0,
            0,
            rep_changes,
        );
        format!(
            "任务自动完成：{}，入账 {} cr，{} 声望 +2。出发时已消耗燃料 {} / 补给 {}。{}",
            mission.title,
            final_reward + contract_bonus,
            mission.faction.label(),
            fuel_cost,
            supplies_cost,
            contract_note
        )
    } else {
        let damage = 6 + i32::from(mission.risk) * 2;
        let repair_loss = damage * 2;
        state.ship.hull = (state.ship.hull - damage).max(0);
        state.player.credits = (state.player.credits - repair_loss).max(0);
        let mut rep_changes = vec![super::adjust_reputation(state, mission.faction, -1)];
        if matches!(mission.kind, MissionKind::PirateHunt) {
            rep_changes.push(super::adjust_reputation(state, Faction::BlackMarket, 1));
        }
        state.missions[index].status = MissionStatus::Failed;
        state.missions[index].accepted_at = None;
        super::push_history(
            state,
            EventKind::MissionFailed,
            format!("任务失败：{}", mission.title),
            -repair_loss,
            -damage,
            0,
            0,
            rep_changes,
        );
        format!(
            "任务自动失败：{}，船体受损 {}，额外损失 {} cr。出发时已消耗燃料 {} / 补给 {}，这趟等于白跑。",
            mission.title, damage, repair_loss, fuel_cost, supplies_cost
        )
    };

    refill_missions(state);
    format!("{}\n{}", summary, super::growth_hint_text(state))
}
