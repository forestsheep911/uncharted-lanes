mod balance;
mod bootstrap;
mod challenge;
mod content;
mod contracts;
mod crew;
mod economy;
mod history;
mod missions;
mod plans;
mod progression;
mod report;
mod text;
mod time;

pub(crate) use self::balance::{
    BACKGROUND_TICK_SECS, BASE_MISSION_SUCCESS, MISSION_BOARD_SIZE, MISSION_RISK_STEP,
    adjust_reputation, apply_resource_delta, apply_training, background_rate_text,
    background_total_text, challenge_loadout_bonus, challenge_research_bonus,
    challenge_resource_cost, clamp_resources_to_capacity, continuous_plan_start_cost,
    crew_total_skill, ensure_resources, growth_hint_text, has_finished_any_mission,
    logistics_reward_bonus, max_fuel, max_supplies, mission_board_tier, mission_loadout_bonus,
    mission_loadout_reward_bonus, mission_resource_cost, reputation_rank, research_label,
    research_level, research_summary, research_upgrade_cost,
};
pub(crate) use self::bootstrap::new_game;
pub(crate) use self::challenge::play_challenge;
pub(crate) use self::content::board_unlock_hint;
#[cfg(test)]
use self::content::generate_mission_by_kind;
use self::content::{
    generate_mission, generate_mission_board, parse_plan_kind, pirate_challenge_variants,
    should_offer_starter_mission, smuggle_challenge_variants, starter_mission,
};
pub use self::crew::{
    crew_text, recruit_candidate, recruits_text, refresh_recruits, talk_text, visit_recruit,
};
pub(crate) use self::economy::{buy_item, repair_ship, train_crew, upgrade_ship};
pub(crate) use self::history::push_history;
pub(crate) use self::missions::{accept_mission, complete_mission, refill_missions};
pub(crate) use self::missions::{refresh_available_missions, refresh_missions_progress};
pub(crate) use self::plans::settle_due_plan;
pub(crate) use self::plans::{clear_plan, set_plan};
pub(crate) use self::progression::{refresh_contract_board, upgrade_research};
pub use self::report::{faction_report_text, weekly_report_text};
pub(crate) use self::text::{
    contracts_view_text, dev_panel_text, help_text, loadout_text, mission_log_text, missions_text,
    next_step_text, quickstart_text, research_text, set_loadout, shop_text, status_text,
};
#[cfg(test)]
pub(crate) use self::time::advance_time;
pub(crate) use self::time::{
    advance_time_quiet, ensure_runtime_content, format_duration, game_now_ts,
    mission_remaining_text, plan_next_tick_at, real_now_ts, set_time_scale,
    settle_offline_progress, tick_time, time_scale_label,
};
pub(crate) use self::time::{mission_brief_line, mission_is_due_at, mission_timing_suffix};

pub const SAVE_VERSION: u32 = 1;

#[cfg(test)]
mod tests {
    use super::*;
    use ::time::OffsetDateTime;

    use crate::model::{
        ActivePlan, EventKind, Faction, Loadout, Mission, MissionKind, MissionStatus, PlanKind,
        ReputationChange,
    };

    #[test]
    fn set_plan_starts_continuous_background_work() {
        let mut state = new_game();
        let output = set_plan(&mut state, "trade", None).unwrap();
        assert!(output.contains("持续结算"));
        assert!(state.active_plan.is_some());
    }

    #[test]
    fn new_game_starts_with_missions() {
        let state = new_game();
        assert!(state.missions.len() >= 4);
        assert!(
            state
                .missions
                .iter()
                .filter(|mission| mission.status == MissionStatus::Available)
                .map(|mission| mission.kind as u8)
                .collect::<std::collections::HashSet<_>>()
                .len()
                >= 3
        );
    }

    #[test]
    fn challenge_best_path_stays_high_reward() {
        let mut state = new_game();
        let picks = vec!["1".to_string(), "2".to_string(), "1".to_string()];
        let result = play_challenge(&mut state, "pirate", &picks).unwrap();
        assert!(result.contains("大获全胜"));
    }

    #[test]
    fn board_tier_increases_with_progress() {
        let mut state = new_game();
        assert_eq!(mission_board_tier(&state), 1);
        state.ship.upgrade_tier = 2;
        assert!(mission_board_tier(&state) >= 2);
    }

    #[test]
    fn clear_plan_removes_active_plan() {
        let mut state = new_game();
        set_plan(&mut state, "trade", None).unwrap();
        clear_plan(&mut state).unwrap();
        assert!(state.active_plan.is_none());
    }

    #[test]
    fn mission_log_shows_accepted_tasks() {
        let mut state = new_game();
        let mission_id = state.missions[0].id;
        accept_mission(&mut state, mission_id).unwrap();
        let log = mission_log_text(&state);
        assert!(log.contains("进行中"));
    }

    #[test]
    fn training_improves_crew_skill() {
        let mut state = new_game();
        let before = crew_total_skill(&state);
        train_crew(&mut state).unwrap();
        assert!(crew_total_skill(&state) > before);
    }

    #[test]
    fn offline_training_settlement_improves_crew_skill() {
        let mut state = new_game();
        let before = crew_total_skill(&state);
        state.active_plan = Some(ActivePlan {
            kind: PlanKind::Training,
            started_at: OffsetDateTime::now_utc().unix_timestamp() - 7200,
            last_processed_at: game_now_ts(&state) - 7200,
            total_ticks: 0,
            total_credits: 0,
        });
        state.last_exit_at = Some(OffsetDateTime::now_utc().unix_timestamp() - 7200);
        let report = settle_offline_progress(&mut state).unwrap();
        assert!(report.contains("训练推进"));
        assert!(crew_total_skill(&state) > before);
    }

    #[test]
    fn talk_without_target_lists_crew() {
        let state = new_game();
        let output = talk_text(&state, None).unwrap();
        assert!(output.contains("Lin"));
        assert!(output.contains("Tao"));
    }

    #[test]
    fn talk_with_target_returns_dialogue() {
        let state = new_game();
        let output = talk_text(&state, Some("Lin")).unwrap();
        assert!(output.contains("Lin："));
    }

    #[test]
    fn visit_all_lists_multiple_recruits() {
        let state = new_game();
        let output = visit_recruit(&state, "all").unwrap();
        assert!(output.contains("人才拜访汇总"));
        assert!(output.matches("== 拜访记录 ==").count() >= 2);
    }

    #[test]
    fn weekly_report_uses_history() {
        let mut state = new_game();
        push_history(
            &mut state,
            EventKind::MissionCompleted,
            "完成任务：测试".to_string(),
            120,
            0,
            -2,
            -1,
            vec![ReputationChange {
                faction: Faction::TradeUnion,
                delta: 2,
            }],
        );
        let report = weekly_report_text(&state);
        assert!(report.contains("总收入：120 cr"));
        assert!(report.contains("商盟: +2"));
    }

    #[test]
    fn faction_report_lists_contracts() {
        let state = new_game();
        let report = faction_report_text(&state);
        assert!(report.contains("联邦"));
        assert!(report.contains("当前委托"));
    }

    #[test]
    fn next_step_recommends_accepting_mission_for_new_game() {
        let state = new_game();
        let output = next_step_text(&state);
        assert!(output.contains("accept"));
    }

    #[test]
    fn new_game_contains_starter_mission() {
        let state = new_game();
        assert!(
            state
                .missions
                .iter()
                .any(|mission| mission.title.contains("新手委托") && mission.risk == 1)
        );
    }

    #[test]
    fn next_step_prioritizes_completing_accepted_mission() {
        let mut state = new_game();
        let mission_id = state.missions[0].id;
        accept_mission(&mut state, mission_id).unwrap();
        let output = next_step_text(&state);
        assert!(output.contains("自动结算"));
        assert!(output.contains("仍在执行中"));
    }

    #[test]
    fn accept_mission_includes_followup_hint() {
        let mut state = new_game();
        let mission_id = state.missions[0].id;
        let output = accept_mission(&mut state, mission_id).unwrap();
        assert!(output.contains("自动结算"));
        assert!(output.contains("已预扣燃料"));
        assert!(output.contains("next"));
    }

    #[test]
    fn complete_mission_includes_next_hint() {
        let mut state = new_game();
        state.ship.firepower = 40;
        state.ship.engine = 30;
        state.player.fuel = 20;
        state.player.supplies = 20;
        state.missions = vec![Mission {
            id: 77,
            kind: MissionKind::Transport,
            title: "兼容结算测试".to_string(),
            reward: 80,
            risk: 0,
            duration_hours: 2,
            accepted_at: Some(game_now_ts(&state) - 7200),
            status: MissionStatus::ReadyToTurnIn,
            faction: Faction::TradeUnion,
        }];
        let output = complete_mission(&mut state, 77).unwrap();
        assert!(output.contains("下一步建议"));
        assert!(output.contains("next"));
    }

    #[test]
    fn next_step_after_growth_budget_points_to_upgrade_path() {
        let mut state = new_game();
        state.player.credits = 220;
        push_history(
            &mut state,
            EventKind::MissionCompleted,
            "完成任务：测试".to_string(),
            80,
            0,
            -2,
            -1,
            vec![],
        );
        let output = next_step_text(&state);
        assert!(output.contains("upgrade"));
    }

    #[test]
    fn mission_requires_resources() {
        let mut state = new_game();
        state.player.fuel = 0;
        let mission_id = state.missions[0].id;
        assert!(accept_mission(&mut state, mission_id).is_err());
    }

    #[test]
    fn tick_time_advances_mission_to_ready() {
        let mut state = new_game();
        state.ship.firepower = 40;
        state.ship.engine = 30;
        state.player.fuel = 20;
        state.player.supplies = 20;
        let mission_id = state.missions[0].id;
        accept_mission(&mut state, mission_id).unwrap();
        let output = tick_time(&mut state, "2h").unwrap();
        assert!(output.contains("任务自动"));
        let mission = state
            .missions
            .iter()
            .find(|mission| mission.id == mission_id)
            .unwrap();
        assert!(matches!(
            mission.status,
            MissionStatus::Completed | MissionStatus::Failed
        ));
    }

    #[test]
    fn oddjob_plan_recovers_credits_from_zero() {
        let mut state = new_game();
        state.player.credits = 0;
        let output = set_plan(&mut state, "oddjob", None).unwrap();
        assert!(output.contains("后台工作"));
        tick_time(&mut state, "2m").unwrap();
        assert!(state.player.credits > 0);
    }

    #[test]
    fn refuel_plan_recovers_fuel_from_zero() {
        let mut state = new_game();
        state.player.fuel = 0;
        let output = set_plan(&mut state, "refuel", None).unwrap();
        assert!(output.contains("后台工作"));
        tick_time(&mut state, "2m").unwrap();
        assert!(state.player.fuel > 0);
    }

    #[test]
    fn refuel_plan_recovers_fuel_across_separate_minute_ticks() {
        let mut state = new_game();
        state.player.fuel = 0;
        set_plan(&mut state, "refuel", None).unwrap();
        tick_time(&mut state, "1m").unwrap();
        assert_eq!(state.player.fuel, 0);
        tick_time(&mut state, "1m").unwrap();
        assert_eq!(state.player.fuel, 1);
    }

    #[test]
    fn resupply_plan_recovers_supplies_from_zero() {
        let mut state = new_game();
        state.player.supplies = 0;
        let output = set_plan(&mut state, "resupply", None).unwrap();
        assert!(output.contains("后台工作"));
        tick_time(&mut state, "2m").unwrap();
        assert!(state.player.supplies > 0);
    }

    #[test]
    fn training_plan_triggers_on_fifth_separate_minute_tick() {
        let mut state = new_game();
        let before = crew_total_skill(&state);
        set_plan(&mut state, "training", None).unwrap();
        for _ in 0..4 {
            tick_time(&mut state, "1m").unwrap();
        }
        assert_eq!(crew_total_skill(&state), before);
        tick_time(&mut state, "1m").unwrap();
        assert!(crew_total_skill(&state) > before);
    }

    #[test]
    fn refuel_plan_respects_dev_time_scale_during_live_settlement() {
        let mut state = new_game();
        state.player.fuel = 0;
        state.dev_mode = true;
        state.time_scale = 60;
        set_plan(&mut state, "refuel", None).unwrap();
        state.last_tick_at = Some(real_now_ts() - 3);
        advance_time(&mut state);
        assert_eq!(state.player.fuel, 1);
    }

    #[test]
    fn patch_plan_recovers_hull_without_credits() {
        let mut state = new_game();
        state.player.credits = 0;
        state.ship.hull = 70;
        let output = set_plan(&mut state, "patch", None).unwrap();
        assert!(output.contains("后台工作"));
        tick_time(&mut state, "2m").unwrap();
        assert!(state.ship.hull > 70);
    }

    #[test]
    fn growth_hint_points_to_resupply_when_supplies_are_empty() {
        let mut state = new_game();
        state.player.supplies = 0;
        let hint = growth_hint_text(&state);
        assert!(hint.contains("plan resupply"));
    }

    #[test]
    fn buying_fuel_and_supplies_respects_capacity() {
        let mut state = new_game();
        state.player.credits = 500;
        state.player.fuel = max_fuel(&state) - 1;
        state.player.supplies = max_supplies(&state) - 1;
        buy_item(&mut state, "fuel").unwrap();
        buy_item(&mut state, "supplies").unwrap();
        assert_eq!(state.player.fuel, max_fuel(&state));
        assert_eq!(state.player.supplies, max_supplies(&state));
    }

    #[test]
    fn background_recovery_respects_capacity() {
        let mut state = new_game();
        state.player.fuel = max_fuel(&state);
        state.player.supplies = max_supplies(&state) - 1;
        set_plan(&mut state, "resupply", None).unwrap();
        tick_time(&mut state, "10m").unwrap();
        assert_eq!(state.player.supplies, max_supplies(&state));
    }

    #[test]
    fn dev_panel_contains_clock_fields() {
        let state = new_game();
        let panel = dev_panel_text(&state);
        assert!(panel.contains("开发模式"));
        assert!(panel.contains("时间倍率"));
        assert!(panel.contains("游戏时间戳"));
    }

    #[test]
    fn loadout_switches_successfully() {
        let mut state = new_game();
        set_loadout(&mut state, "combat").unwrap();
        assert!(matches!(state.ship.loadout, Loadout::Combat));
    }

    #[test]
    fn new_game_starts_with_recruits() {
        let state = new_game();
        assert!(state.recruits.len() >= 3);
    }

    #[test]
    fn can_recruit_specialist() {
        let mut state = new_game();
        state.player.credits = 1000;
        let recruit_id = state.recruits[0].id;
        let before = state.player.crew.len();
        recruit_candidate(&mut state, recruit_id).unwrap();
        assert!(state.player.crew.len() == before + 1);
    }

    #[test]
    fn mission_titles_have_variation() {
        let mut titles = std::collections::HashSet::new();
        for id in 0..20 {
            let mission = generate_mission_by_kind(id, MissionKind::Transport, 1);
            titles.insert(mission.title);
        }
        assert!(titles.len() >= 2);
    }

    #[test]
    fn smuggle_challenge_best_path_stays_high_reward() {
        let mut state = new_game();
        let picks = vec!["2".to_string(), "1".to_string(), "2".to_string()];
        let result = play_challenge(&mut state, "smuggle", &picks).unwrap();
        assert!(result.contains("获得"));
    }

    #[test]
    fn can_upgrade_research() {
        let mut state = new_game();
        state.player.credits = 500;
        state.player.supplies = 10;
        let output = upgrade_research(&mut state, "propulsion").unwrap();
        assert!(output.contains("推进研发已提升至 Lv1"));
        assert_eq!(state.research.propulsion, 1);
    }

    #[test]
    fn propulsion_reduces_fuel_cost() {
        let mut state = new_game();
        state.research.propulsion = 2;
        let (fuel, supplies) = mission_resource_cost(&state, &MissionKind::Transport);
        assert_eq!(fuel, 0);
        assert_eq!(supplies, 1);
    }

    #[test]
    fn tactics_improves_training_output() {
        let mut state = new_game();
        state.research.tactics = 1;
        let before = crew_total_skill(&state);
        apply_training(&mut state, 2);
        assert_eq!(crew_total_skill(&state) - before, 4);
    }

    #[test]
    fn new_game_starts_with_contracts() {
        let state = new_game();
        assert_eq!(state.contracts.len(), 4);
    }

    #[test]
    fn matching_contract_grants_bonus() {
        let mut state = new_game();
        state.player.credits = 0;
        state.player.fuel = 20;
        state.player.supplies = 20;
        state.ship.firepower = 40;
        state.ship.engine = 30;
        state.contracts = vec![crate::model::FactionContract {
            faction: Faction::TradeUnion,
            preferred_kind: MissionKind::Transport,
            bonus_credits: 25,
            bonus_reputation: 1,
            note: "测试委托".to_string(),
        }];
        state.missions = vec![Mission {
            id: 99,
            kind: MissionKind::Transport,
            title: "测试运输".to_string(),
            reward: 80,
            risk: 0,
            duration_hours: 2,
            accepted_at: Some(game_now_ts(&state) - 7200),
            status: MissionStatus::ReadyToTurnIn,
            faction: Faction::TradeUnion,
        }];

        let result = complete_mission(&mut state, 99).unwrap();
        assert!(result.contains("触发商盟委托"));
        assert!(state.player.credits >= 105);
    }
}
