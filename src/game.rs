mod contracts;
mod crew;
mod report;

use anyhow::{Result, anyhow, bail};
use rand::Rng;
use rand::prelude::IndexedRandom;
use time::OffsetDateTime;

use self::contracts::{
    contract_bonus_for_mission, contracts_brief_lines, contracts_text, ensure_contracts,
    refresh_contracts,
};
pub use self::crew::{
    crew_text, recruit_candidate, recruits_text, refresh_recruits, talk_text, visit_recruit,
};
pub use self::report::{faction_report_text, weekly_report_text};
use crate::model::{
    ActivePlan, CrewMember, EventKind, Faction, FactionReputation, GameState, HistoryEvent,
    Loadout, Mission, MissionKind, MissionStatus, PlanKind, Player, ReputationChange,
    ResearchState, Ship,
};

pub const SAVE_VERSION: u32 = 1;
const BASE_MISSION_SUCCESS: i32 = 32;
const MISSION_RISK_STEP: i32 = 5;
const OFFLINE_VARIANCE_MAX: i32 = 12;
const MISSION_BOARD_SIZE: usize = 5;
type ChallengeScene = (&'static str, [i32; 3], &'static str);

pub fn new_game() -> GameState {
    let mut state = GameState {
        save_version: SAVE_VERSION,
        player: Player {
            name: "新任舰长".to_string(),
            credits: 250,
            fuel: 12,
            supplies: 10,
            crew: vec![
                CrewMember {
                    name: "Lin".to_string(),
                    role: "领航员".to_string(),
                    skill: 2,
                },
                CrewMember {
                    name: "Tao".to_string(),
                    role: "工程员".to_string(),
                    skill: 2,
                },
            ],
        },
        ship: Ship {
            name: "拾荒者号".to_string(),
            model: "Kite-class".to_string(),
            hull: 100,
            max_hull: 100,
            cargo_capacity: 20,
            firepower: 8,
            engine: 7,
            upgrade_tier: 1,
            loadout: Loadout::Balanced,
        },
        reputations: vec![
            FactionReputation {
                faction: Faction::Federation,
                value: 0,
            },
            FactionReputation {
                faction: Faction::TradeUnion,
                value: 5,
            },
            FactionReputation {
                faction: Faction::FringeStation,
                value: 10,
            },
            FactionReputation {
                faction: Faction::BlackMarket,
                value: -5,
            },
        ],
        missions: Vec::new(),
        active_plan: None,
        last_exit_at: None,
        next_mission_id: 1,
        next_recruit_id: 1,
        recruits: Vec::new(),
        history: Vec::new(),
        research: ResearchState::default(),
        contracts: Vec::new(),
    };

    refill_missions(&mut state);
    crew::refill_recruits(&mut state);
    ensure_contracts(&mut state);
    push_history(
        &mut state,
        EventKind::NewGame,
        "创建新游戏".to_string(),
        0,
        0,
        0,
        0,
        vec![],
    );
    state
}

pub fn status_text(state: &GameState) -> String {
    let plan = match &state.active_plan {
        Some(plan) => format!(
            "{}，剩余 {} 小时计划内结算",
            plan.kind.label(),
            plan.duration_secs / 3600
        ),
        None => "无".to_string(),
    };

    let accepted: Vec<String> = state
        .missions
        .iter()
        .filter(|mission| mission.status == MissionStatus::Accepted)
        .map(|mission| format!("#{} {}", mission.id, mission.title))
        .collect();

    let mut lines = vec![
        "== 当前状态 ==".to_string(),
        format!("舰长：{}", state.player.name),
        format!("资金：{} cr", state.player.credits),
        format!("燃料：{}", state.player.fuel),
        format!("补给：{}", state.player.supplies),
        format!(
            "飞船：{} ({}) | 耐久 {}/{} | 货仓 {} | 火力 {} | 引擎 {} | 升级 T{} | 配置 {}",
            state.ship.name,
            state.ship.model,
            state.ship.hull,
            state.ship.max_hull,
            state.ship.cargo_capacity,
            state.ship.firepower,
            state.ship.engine,
            state.ship.upgrade_tier,
            state.ship.loadout.label()
        ),
        format!("船员：{}", state.player.crew.len()),
        format!("船员总技能：{}", crew_total_skill(state)),
        format!("研发：{}", research_summary(state)),
        format!("任务板等级：{}", mission_board_tier(state)),
        format!("挂机计划：{}", plan),
    ];
    lines.extend(contracts_brief_lines(state));
    lines.extend([
        "声望：".to_string(),
    ]);

    for rep in &state.reputations {
        lines.push(format!(
            "  {}: {} ({})",
            rep.faction.label(),
            rep.value,
            reputation_rank(rep.value)
        ));
    }

    if accepted.is_empty() {
        lines.push("当前任务：无".to_string());
    } else {
        lines.push(format!("当前任务：{}", accepted.join(" | ")));
    }
    lines.push("提示：输入 `next` 获取当前局面下的推荐动作。".to_string());

    lines.join("\n")
}

pub fn quickstart_text() -> String {
    [
        "== 新手引导 ==",
        "1. 先输入 `next`，看系统按你当前局面推荐做什么。",
        "2. 输入 `missions` 查看任务板，先接一单低风险任务。",
        "3. 输入 `accept <id>` 接任务，再用 `complete <id>` 结算结果。",
        "4. 赚到第一笔钱后，优先尝试 `upgrade`、`buy crew` 或 `train` 提升能力。",
        "5. 下线前用 `plan trade 2h`、`plan salvage 2h` 或 `plan training 2h` 设置挂机计划。",
        "6. 有余钱后试试 `research propulsion` 或 `research tactics`，先把基础研发铺起来。",
        "7. 想冲高收益时，用 `challenge pirate 1 2 1` 或 `challenge smuggle 2 1 2` 体验主动挑战。",
    ]
    .join("\n")
}

pub fn next_step_text(state: &GameState) -> String {
    let mut lines = vec!["== 当前建议 ==".to_string()];

    if state.ship.hull < state.ship.max_hull / 2 && state.player.credits >= 20 {
        lines.push("飞船耐久偏低，建议先输入 `repair`，避免后续任务亏损扩大。".to_string());
    }

    if state.player.fuel <= 2 {
        lines.push("燃料偏低，建议先输入 `buy fuel` 补充出航资源。".to_string());
    }
    if state.player.supplies <= 2 {
        lines.push("补给偏低，建议先输入 `buy supplies` 补充基础消耗。".to_string());
    }

    let accepted: Vec<&Mission> = state
        .missions
        .iter()
        .filter(|mission| mission.status == MissionStatus::Accepted)
        .collect();
    if !accepted.is_empty() {
        lines.push("你手上有进行中的任务，优先结算会更稳。".to_string());
        for mission in accepted {
            lines.push(format!(
                "可执行：`complete {}` 完成 [{}] {}",
                mission.id,
                mission.kind.label(),
                mission.title
            ));
        }
        return lines.join("\n");
    }

    if has_finished_any_mission(state) && state.player.credits >= 200 && state.ship.upgrade_tier < 3 {
        lines.push("你已经攒到一笔钱，适合开始做成长投入。".to_string());
        lines.push(growth_hint_text(state));
        return lines.join("\n");
    }

    if has_finished_any_mission(state) && state.player.credits >= 90 {
        lines.push("可以开始补强队伍了。".to_string());
        lines.push(growth_hint_text(state));
        return lines.join("\n");
    }

    let available: Vec<&Mission> = state
        .missions
        .iter()
        .filter(|mission| mission.status == MissionStatus::Available)
        .collect();
    if !available.is_empty() {
        let mission = available[0];
        lines.push("当前最稳的是先接一单任务，跑通一轮现金流。".to_string());
        lines.push(format!(
            "可执行：`accept {}` 接取 [{}] {}",
            mission.id,
            mission.kind.label(),
            mission.title
        ));
        lines.push("如果想先看全列表，输入 `missions`。".to_string());
        return lines.join("\n");
    }

    lines.push("如果暂时没有明确目标，先跑一轮基础经营最稳。".to_string());
    lines.push("可执行：`missions` 看任务，`contracts` 看势力偏好，或下线前 `plan trade 2h`。".to_string());
    lines.push("想看完整命令输入 `help`，想看固定上手流程输入 `guide`。".to_string());
    lines.join("\n")
}

pub fn research_text(state: &GameState) -> String {
    let mut lines = vec![
        "== 舰队研发 ==".to_string(),
        format!("当前研发：{}", research_summary(state)),
        "propulsion  推进技术：降低多数行动的燃料消耗".to_string(),
        "logistics   后勤技术：降低补给消耗，并小幅提高货运类收益".to_string(),
        "tactics     战术技术：提高训练成效，并强化高风险行动把握".to_string(),
    ];

    for field in ["propulsion", "logistics", "tactics"] {
        let level = research_level(state, field);
        if level >= 3 {
            lines.push(format!("{field}: Lv{level}，已达到当前上限"));
        } else {
            let (credits, supplies) = research_upgrade_cost(level);
            lines.push(format!(
                "{field}: Lv{level} -> Lv{} 需要 {} cr + {} 补给",
                level + 1,
                credits,
                supplies
            ));
        }
    }

    lines.push("输入 `research <propulsion|logistics|tactics>` 投入研发。".to_string());
    lines.join("\n")
}

pub fn contracts_view_text(state: &GameState) -> String {
    contracts_text(state)
}

pub fn ensure_runtime_content(state: &mut GameState) {
    crew::ensure_runtime_content(state);
    ensure_contracts(state);
}

pub fn refresh_contract_board(state: &mut GameState) -> String {
    refresh_contracts(state);
    push_history(
        state,
        EventKind::ContractRefresh,
        "刷新势力委托".to_string(),
        0,
        0,
        0,
        0,
        vec![],
    );
    "已刷新一轮势力委托。".to_string()
}

pub fn upgrade_research(state: &mut GameState, field: &str) -> Result<String> {
    if !matches!(field, "propulsion" | "logistics" | "tactics") {
        bail!("研发方向只支持 propulsion / logistics / tactics");
    }
    let level = research_level(state, field);
    if level >= 3 {
        bail!("{}研发已达到当前上限", research_label(field));
    }

    let (credit_cost, supplies_cost) = research_upgrade_cost(level);
    if state.player.credits < credit_cost {
        bail!("资金不足，{}研发需要 {} cr", research_label(field), credit_cost);
    }
    ensure_resources(state, 0, supplies_cost)?;

    state.player.credits -= credit_cost;
    apply_resource_delta(state, 0, -supplies_cost);
    match field {
        "propulsion" => state.research.propulsion += 1,
        "logistics" => state.research.logistics += 1,
        "tactics" => state.research.tactics += 1,
        _ => unreachable!(),
    }
    push_history(
        state,
        EventKind::Research,
        format!("完成{}研发 Lv{}", research_label(field), level + 1),
        -credit_cost,
        0,
        0,
        -supplies_cost,
        vec![],
    );

    Ok(format!(
        "{}研发已提升至 Lv{}。",
        research_label(field),
        research_level(state, field)
    ))
}

pub fn loadout_text(state: &GameState) -> String {
    [
        "== 出航配置 ==",
        &format!("当前配置：{}", state.ship.loadout.label()),
        "balanced  均衡配置，不偏科",
        "combat    强化战斗准备，利于巡逻/海盗挑战",
        "cargo     强化货运准备，利于运输/走私收益",
    ]
    .join("\n")
}

pub fn set_loadout(state: &mut GameState, raw: &str) -> Result<String> {
    let loadout = match raw {
        "balanced" => Loadout::Balanced,
        "combat" => Loadout::Combat,
        "cargo" => Loadout::Cargo,
        _ => bail!("配置只支持 balanced / combat / cargo"),
    };
    state.ship.loadout = loadout;
    Ok(format!("已切换出航配置为：{}。", loadout.label()))
}

pub fn missions_text(state: &GameState) -> String {
    let mut lines = vec!["== 任务列表 ==".to_string()];
    for mission in state
        .missions
        .iter()
        .filter(|mission| mission.status == MissionStatus::Available)
    {
        lines.push(format!(
            "#{:02} [{}] {} | 状态 {} | 奖励 {} cr | 风险 {} | {}h | 阵营 {}",
            mission.id,
            mission.kind.label(),
            mission.title,
            mission.status.label(),
            mission.reward,
            mission.risk,
            mission.duration_hours,
            mission.faction.label()
        ));
    }

    if lines.len() == 1 {
        lines.push("暂无可接任务，输入 `missions` 前会自动补货。".to_string());
    } else {
        lines.push(format!(
            "任务板等级 {}：已解锁 {}。",
            mission_board_tier(state),
            board_unlock_hint(state)
        ));
    }

    lines.join("\n")
}

pub fn mission_log_text(state: &GameState) -> String {
    let mut lines = vec!["== 任务日志 ==".to_string()];
    for mission in &state.missions {
        if mission.status != MissionStatus::Available {
            lines.push(format!(
                "#{:02} [{}] {} | {}",
                mission.id,
                mission.kind.label(),
                mission.title,
                mission.status.label()
            ));
        }
    }

    if lines.len() == 1 {
        lines.push("暂无已接取或已完成任务。".to_string());
    }

    lines.join("\n")
}

pub fn refill_missions(state: &mut GameState) {
    if should_offer_starter_mission(state)
        && !state
            .missions
            .iter()
            .any(|mission| mission.status == MissionStatus::Available && mission.risk <= 1)
    {
        state
            .missions
            .push(starter_mission(state.next_mission_id));
        state.next_mission_id += 1;
    }

    let available_count = state
        .missions
        .iter()
        .filter(|mission| mission.status == MissionStatus::Available)
        .count();

    if available_count >= MISSION_BOARD_SIZE {
        return;
    }

    let missing = MISSION_BOARD_SIZE - available_count;
    let board = generate_mission_board(state.next_mission_id, mission_board_tier(state));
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
        < MISSION_BOARD_SIZE
    {
        state.missions.push(generate_mission(
            state.next_mission_id,
            mission_board_tier(state),
        ));
        state.next_mission_id += 1;
    }
}

fn refresh_available_missions(state: &mut GameState) {
    state
        .missions
        .retain(|mission| mission.status != MissionStatus::Available);
    refill_missions(state);
}

pub fn accept_mission(state: &mut GameState, mission_id: u32) -> Result<String> {
    let Some(mission) = state
        .missions
        .iter_mut()
        .find(|mission| mission.id == mission_id)
    else {
        bail!("找不到任务 #{mission_id}");
    };

    if mission.status != MissionStatus::Available {
        bail!("任务 #{mission_id} 当前不可接");
    }

    mission.status = MissionStatus::Accepted;
    Ok(format!(
        "已接受任务 #{}：{}\n下一步建议：输入 `complete {}` 结算这单，或输入 `next` 查看当前推荐。",
        mission.id, mission.title, mission.id
    ))
}

pub fn complete_mission(state: &mut GameState, mission_id: u32) -> Result<String> {
    let Some(index) = state
        .missions
        .iter()
        .position(|mission| mission.id == mission_id)
    else {
        bail!("找不到任务 #{mission_id}");
    };

    let mission = state.missions[index].clone();
    if mission.status != MissionStatus::Accepted {
        bail!("任务 #{mission_id} 不是进行中状态");
    }
    let (fuel_cost, supplies_cost) = mission_resource_cost(state, &mission.kind);
    ensure_resources(state, fuel_cost, supplies_cost)?;
    apply_resource_delta(state, -fuel_cost, -supplies_cost);

    let mut rng = rand::rng();
    let ship_power = state.ship.firepower + state.ship.engine + state.player.crew.len() as i32;
    let crew_bonus = crew_total_skill(state) / 2;
    let tutorial_bonus = if should_offer_starter_mission(state) { 18 } else { 0 };
    let success_roll: i32 = rng.random_range(0..100)
        + ship_power
        + crew_bonus
        + mission_loadout_bonus(state, &mission.kind)
        + tutorial_bonus;
    let threshold = BASE_MISSION_SUCCESS + i32::from(mission.risk) * MISSION_RISK_STEP;

    let summary = if success_roll >= threshold {
        let final_reward = mission.reward
            + mission_loadout_reward_bonus(state, &mission.kind)
            + logistics_reward_bonus(state, &mission.kind);
        let contract = contract_bonus_for_mission(state, &mission).cloned();
        let contract_bonus = contract.as_ref().map_or(0, |item| item.bonus_credits);
        state.player.credits += final_reward + contract_bonus;
        let mut rep_changes = vec![adjust_reputation(state, mission.faction, 2)];
        let mut contract_note = String::new();
        if let Some(contract) = contract {
            rep_changes.push(adjust_reputation(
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
            rep_changes.push(adjust_reputation(state, Faction::BlackMarket, -1));
        } else if matches!(mission.kind, MissionKind::Transport) {
            rep_changes.push(adjust_reputation(state, Faction::FringeStation, 1));
        } else if matches!(mission.kind, MissionKind::Procurement) {
            rep_changes.push(adjust_reputation(state, Faction::TradeUnion, 1));
        }
        state.missions[index].status = MissionStatus::Completed;
        push_history(
            state,
            EventKind::MissionCompleted,
            format!("完成任务：{}", mission.title),
            final_reward + contract_bonus,
            0,
            -fuel_cost,
            -supplies_cost,
            rep_changes,
        );
        format!(
            "任务成功：{}，获得 {} cr，{} 声望 +2。{}",
            mission.title,
            final_reward + contract_bonus,
            mission.faction.label(),
            contract_note
        )
    } else {
        let damage = 6 + i32::from(mission.risk) * 2;
        let repair_loss = damage * 2;
        state.ship.hull = (state.ship.hull - damage).max(0);
        state.player.credits = (state.player.credits - repair_loss).max(0);
        let mut rep_changes = vec![adjust_reputation(state, mission.faction, -1)];
        if matches!(mission.kind, MissionKind::PirateHunt) {
            rep_changes.push(adjust_reputation(state, Faction::BlackMarket, 1));
        }
        state.missions[index].status = MissionStatus::Failed;
        push_history(
            state,
            EventKind::MissionFailed,
            format!("任务失败：{}", mission.title),
            -repair_loss,
            -damage,
            -fuel_cost,
            -supplies_cost,
            rep_changes,
        );
        format!(
            "任务失败：{}，船体受损 {}，额外损失 {} cr。",
            mission.title, damage, repair_loss
        )
    };

    refill_missions(state);
    Ok(format!(
        "{}\n{}\n下一步建议：输入 `next` 查看当前推荐。",
        summary,
        growth_hint_text(state)
    ))
}

pub fn set_plan(state: &mut GameState, kind: &str, duration: &str) -> Result<String> {
    let parsed_kind = parse_plan_kind(kind)?;
    let seconds = parse_duration(duration)?;
    let hours = (seconds / 3600) as i32;
    let (fuel_cost, supplies_cost) = plan_resource_cost(state, parsed_kind, hours);
    ensure_resources(state, fuel_cost, supplies_cost)?;
    apply_resource_delta(state, -fuel_cost, -supplies_cost);

    state.active_plan = Some(ActivePlan {
        kind: parsed_kind,
        started_at: OffsetDateTime::now_utc().unix_timestamp(),
        duration_secs: seconds,
        expected_risk: match parsed_kind {
            PlanKind::Trade => 2,
            PlanKind::Patrol => 4,
            PlanKind::Salvage => 3,
            PlanKind::Training => 1,
        },
    });

    Ok(format!(
        "已设置挂机计划：{}，时长 {} 小时。",
        parsed_kind.label(),
        seconds / 3600
    ))
}

pub fn clear_plan(state: &mut GameState) -> Result<String> {
    if state.active_plan.take().is_some() {
        Ok("已取消当前挂机计划。".to_string())
    } else {
        bail!("当前没有挂机计划");
    }
}

pub fn settle_offline_progress(state: &mut GameState) -> Option<String> {
    let plan = state.active_plan.clone()?;
    let last_exit = state.last_exit_at?;
    let now = OffsetDateTime::now_utc().unix_timestamp();
    let elapsed = (now - last_exit).max(0).min(plan.duration_secs);

    if elapsed <= 0 {
        state.active_plan = None;
        return Some("检测到挂机计划，但离线时间不足，未产生收益。".to_string());
    }

    let hours = ((elapsed as f64) / 3600.0).ceil() as i32;
    let mut rng = rand::rng();
    let base_reward = match plan.kind {
        PlanKind::Trade => 32 + i32::from(state.research.logistics) * 4,
        PlanKind::Patrol => 28,
        PlanKind::Salvage => 36,
        PlanKind::Training => 12,
    };
    let reward = base_reward * hours + rng.random_range(0..=OFFLINE_VARIANCE_MAX);
    let risk_roll: i32 = rng.random_range(0..100);
    let mut damage = 0;

    if risk_roll < i32::from(plan.expected_risk) * 8 {
        damage = rng.random_range(3..=10);
        state.ship.hull = (state.ship.hull - damage).max(0);
    }

    let mut rep_changes = Vec::new();
    match plan.kind {
        PlanKind::Trade => rep_changes.push(adjust_reputation(state, Faction::TradeUnion, 1)),
        PlanKind::Patrol => rep_changes.push(adjust_reputation(state, Faction::Federation, 1)),
        PlanKind::Salvage => rep_changes.push(adjust_reputation(state, Faction::FringeStation, 1)),
        PlanKind::Training => {
            apply_training(state, hours);
        }
    }

    if !matches!(plan.kind, PlanKind::Training) {
        state.player.credits += reward;
    }
    push_history(
        state,
        EventKind::OfflinePlan,
        format!("离线计划结算：{}", plan.kind.label()),
        if matches!(plan.kind, PlanKind::Training) {
            0
        } else {
            reward
        },
        -damage,
        0,
        0,
        rep_changes,
    );

    state.active_plan = None;

    Some(format!(
        "== 离线结算 ==\n计划：{}\n离线时长：{} 小时\n收益：{}\n损伤：{}\n",
        plan.kind.label(),
        hours,
        if matches!(plan.kind, PlanKind::Training) {
            format!("训练完成，船员总技能提升至 {}", crew_total_skill(state))
        } else {
            format!("{reward} cr")
        },
        if damage == 0 {
            "无".to_string()
        } else {
            format!("船体 -{damage}")
        }
    ))
}

pub fn repair_ship(state: &mut GameState) -> Result<String> {
    let missing = state.ship.max_hull - state.ship.hull;
    if missing <= 0 {
        bail!("船体状态完好，无需维修");
    }

    let cost = missing * 2;
    if state.player.credits < cost {
        bail!("资金不足，维修需要 {cost} cr");
    }

    state.player.credits -= cost;
    state.ship.hull = state.ship.max_hull;
    push_history(
        state,
        EventKind::Repair,
        "维修飞船".to_string(),
        -cost,
        missing,
        0,
        -1,
        vec![],
    );
    Ok(format!("维修完成，花费 {cost} cr。"))
}

pub fn upgrade_ship(state: &mut GameState) -> Result<String> {
    let cost = 120 + state.ship.upgrade_tier as i32 * 80;
    if state.player.credits < cost {
        bail!("资金不足，升级需要 {cost} cr");
    }

    state.player.credits -= cost;
    state.ship.upgrade_tier += 1;
    state.ship.max_hull += 15;
    state.ship.hull = state.ship.max_hull;
    state.ship.cargo_capacity += 5;
    state.ship.firepower += 2;
    state.ship.engine += 1;
    refresh_available_missions(state);
    push_history(
        state,
        EventKind::Upgrade,
        format!("飞船升级至 T{}", state.ship.upgrade_tier),
        -cost,
        0,
        0,
        -2,
        vec![],
    );

    Ok(format!(
        "升级完成，飞船提升至 T{}，花费 {cost} cr。任务板升级为 Lv{}。",
        state.ship.upgrade_tier,
        mission_board_tier(state)
    ))
}

pub fn train_crew(state: &mut GameState) -> Result<String> {
    if state.player.credits < 60 {
        bail!("资金不足，训练需要 60 cr");
    }
    ensure_resources(state, 0, 1)?;

    state.player.credits -= 60;
    apply_resource_delta(state, 0, -1);
    apply_training(state, 2);
    push_history(
        state,
        EventKind::Train,
        "在线训练船员".to_string(),
        -60,
        0,
        0,
        -1,
        vec![],
    );
    Ok(format!(
        "训练完成，当前船员总技能为 {}。",
        crew_total_skill(state)
    ))
}

pub fn shop_text() -> String {
    [
        "== 商店 ==",
        "repair            维修飞船，价格取决于损伤",
        "upgrade           提升飞船等级，增强货仓/火力/引擎",
        "loadout <type>    切换出航配置: balanced / combat / cargo",
        "buy crew          招募一名普通船员，花费 90 cr",
        "buy ship          更换为 Sparrow Mk2，花费 420 cr",
        "train             花费 60 cr 训练现有船员",
        "buy fuel          购买 6 单位燃料，花费 30 cr",
        "buy supplies      购买 5 单位补给，花费 25 cr",
    ]
    .join("\n")
}

pub fn buy_item(state: &mut GameState, item: &str) -> Result<String> {
    match item {
        "crew" => {
            if state.player.credits < 90 {
                bail!("资金不足，招募船员需要 90 cr");
            }
            state.player.credits -= 90;
            state.player.crew.push(CrewMember {
                name: format!("Crew-{}", state.player.crew.len() + 1),
                role: "通用船员".to_string(),
                skill: 1,
            });
            push_history(
                state,
                EventKind::BuyCrew,
                "招募新船员".to_string(),
                -90,
                0,
                0,
                0,
                vec![],
            );
            Ok("已招募 1 名通用船员。".to_string())
        }
        "ship" => {
            if state.player.credits < 420 {
                bail!("资金不足，购入新船需要 420 cr");
            }
            state.player.credits -= 420;
            state.ship.name = "麻雀 Mk2".to_string();
            state.ship.model = "Sparrow Mk2".to_string();
            state.ship.max_hull = 140;
            state.ship.hull = 140;
            state.ship.cargo_capacity = 32;
            state.ship.firepower = 12;
            state.ship.engine = 10;
            state.ship.upgrade_tier = state.ship.upgrade_tier.max(2);
            refresh_available_missions(state);
            push_history(
                state,
                EventKind::BuyShip,
                "购买 Sparrow Mk2".to_string(),
                -420,
                0,
                0,
                0,
                vec![],
            );
            Ok(format!(
                "已更换为 Sparrow Mk2。任务板升级为 Lv{}。",
                mission_board_tier(state)
            ))
        }
        "fuel" => {
            if state.player.credits < 30 {
                bail!("资金不足，补充燃料需要 30 cr");
            }
            state.player.credits -= 30;
            apply_resource_delta(state, 6, 0);
            push_history(
                state,
                EventKind::BuyFuel,
                "购买燃料补给包".to_string(),
                -30,
                0,
                6,
                0,
                vec![],
            );
            Ok("已补充 6 单位燃料。".to_string())
        }
        "supplies" => {
            if state.player.credits < 25 {
                bail!("资金不足，补给补充需要 25 cr");
            }
            state.player.credits -= 25;
            apply_resource_delta(state, 0, 5);
            push_history(
                state,
                EventKind::BuySupplies,
                "购买常规补给包".to_string(),
                -25,
                0,
                0,
                5,
                vec![],
            );
            Ok("已补充 5 单位补给。".to_string())
        }
        _ => bail!("可购买项目只有 `crew` / `ship` / `fuel` / `supplies`"),
    }
}

pub fn play_challenge(state: &mut GameState, kind: &str, inputs: &[String]) -> Result<String> {
    if inputs.len() < 3 {
        bail!("挑战至少需要 3 个选择，示例：challenge pirate 1 2 1");
    }
    let (fuel_cost, supplies_cost) = challenge_resource_cost(state, kind)?;
    ensure_resources(state, fuel_cost, supplies_cost)?;
    apply_resource_delta(state, -fuel_cost, -supplies_cost);

    let mut score = state.ship.firepower
        + state.ship.engine
        + state.player.crew.len() as i32
        + crew_total_skill(state) / 2;
    score += challenge_loadout_bonus(state, kind);
    score += challenge_research_bonus(state, kind);
    let (title, scenes) = match kind {
        "pirate" => (
            "== 主动挑战：清剿海盗 ==".to_string(),
            pirate_challenge_variants(),
        ),
        "smuggle" => (
            "== 主动挑战：黑市走私 ==".to_string(),
            smuggle_challenge_variants(),
        ),
        _ => bail!("挑战类型只支持 pirate 或 smuggle"),
    };
    let mut rng = rand::rng();
    let choices = scenes.choose(&mut rng).expect("challenge scene variants");

    let mut log = vec![title];

    for (idx, (prompt, delta, options)) in choices.iter().enumerate() {
        let choice = inputs[idx]
            .parse::<usize>()
            .map_err(|_| anyhow!("选择必须是数字"))?;
        if !(1..=3).contains(&choice) {
            bail!("第 {} 轮选择必须为 1~3", idx + 1);
        }
        score += delta[choice - 1];
        log.push(format!(
            "第 {} 轮：{} | 你的选择 {} ({})",
            idx + 1,
            prompt,
            choice,
            options
        ));
    }

    match kind {
        "pirate" => {
            let reward = 145;
            if score >= 21 {
                state.player.credits += reward;
                let rep_changes = vec![
                    adjust_reputation(state, Faction::Federation, 2),
                    adjust_reputation(state, Faction::BlackMarket, -2),
                    adjust_reputation(state, Faction::FringeStation, 1),
                ];
                push_history(
                    state,
                    EventKind::ChallengePirate,
                    "主动挑战：清剿海盗，大获全胜".to_string(),
                    reward,
                    0,
                    -fuel_cost,
                    -supplies_cost,
                    rep_changes,
                );
                log.push(format!("结果：大获全胜，获得 {} cr。", reward));
            } else if score >= 17 {
                let partial = 72;
                state.player.credits += partial;
                state.ship.hull = (state.ship.hull - 10).max(0);
                let rep_changes = vec![
                    adjust_reputation(state, Faction::Federation, 1),
                    adjust_reputation(state, Faction::FringeStation, 1),
                ];
                push_history(
                    state,
                    EventKind::ChallengePirate,
                    "主动挑战：清剿海盗，险胜".to_string(),
                    partial,
                    -10,
                    -fuel_cost,
                    -supplies_cost,
                    rep_changes,
                );
                log.push(format!("结果：险胜，获得 {} cr，船体 -10。", partial));
            } else {
                state.ship.hull = (state.ship.hull - 20).max(0);
                state.player.credits = (state.player.credits - 45).max(0);
                let rep_changes = vec![
                    adjust_reputation(state, Faction::Federation, -1),
                    adjust_reputation(state, Faction::BlackMarket, 1),
                ];
                push_history(
                    state,
                    EventKind::ChallengePirate,
                    "主动挑战：清剿海盗，失败".to_string(),
                    -45,
                    -20,
                    -fuel_cost,
                    -supplies_cost,
                    rep_changes,
                );
                log.push("结果：行动失败，船体 -20，额外损失 45 cr。".to_string());
            }
        }
        "smuggle" => {
            let reward = 158;
            if score >= 20 {
                state.player.credits += reward;
                let rep_changes = vec![
                    adjust_reputation(state, Faction::BlackMarket, 3),
                    adjust_reputation(state, Faction::TradeUnion, 1),
                    adjust_reputation(state, Faction::Federation, -1),
                ];
                push_history(
                    state,
                    EventKind::ChallengeSmuggle,
                    "主动挑战：黑市走私，成功出手".to_string(),
                    reward,
                    0,
                    -fuel_cost,
                    -supplies_cost,
                    rep_changes,
                );
                log.push(format!("结果：货物安全出手，获得 {} cr。", reward));
            } else if score >= 16 {
                let partial = 86;
                state.player.credits += partial;
                let rep_changes = vec![
                    adjust_reputation(state, Faction::BlackMarket, 1),
                    adjust_reputation(state, Faction::Federation, -1),
                ];
                push_history(
                    state,
                    EventKind::ChallengeSmuggle,
                    "主动挑战：黑市走私，低价脱手".to_string(),
                    partial,
                    0,
                    -fuel_cost,
                    -supplies_cost,
                    rep_changes,
                );
                log.push(format!("结果：低价脱手，获得 {} cr。", partial));
            } else {
                state.player.credits = (state.player.credits - 55).max(0);
                state.ship.hull = (state.ship.hull - 12).max(0);
                let rep_changes = vec![
                    adjust_reputation(state, Faction::BlackMarket, -1),
                    adjust_reputation(state, Faction::Federation, -2),
                ];
                push_history(
                    state,
                    EventKind::ChallengeSmuggle,
                    "主动挑战：黑市走私，被联邦追缉".to_string(),
                    -55,
                    -12,
                    -fuel_cost,
                    -supplies_cost,
                    rep_changes,
                );
                log.push("结果：联邦追缉，货损与罚没共计 55 cr，船体 -12。".to_string());
            }
        }
        _ => unreachable!(),
    }

    Ok(log.join("\n"))
}

pub fn help_text() -> String {
    [
        "== 可用命令 ==",
        "help / ?                  查看帮助",
        "guide                     查看新手引导",
        "next                      查看当前局面下推荐做什么",
        "status                    查看当前状态",
        "missions                  查看可接任务",
        "crew                      查看船员详情",
        "talk <名字|all>           与船员对话",
        "recruits [refresh]        查看或刷新人才线索",
        "visit <id|all>            拜访候选人才",
        "recruit <id>              招募候选人才",
        "contracts [refresh]       查看或刷新势力委托",
        "research [方向]           查看或投入舰队研发",
        "report week               查看最近 7 天经营周报",
        "report faction            查看当前势力关系简报",
        "loadout [type]            查看或切换出航配置",
        "log                       查看已接/已完成任务",
        "accept <id>               接受任务",
        "complete <id>             完成任务并结算",
        "plan <trade|patrol|salvage|training> <2h|4h|6h>",
        "plan clear                取消挂机计划",
        "shop                      查看商店",
        "repair                    维修飞船",
        "upgrade                   升级飞船",
        "train                     花费 60 cr 训练现有船员",
        "buy <crew|ship|fuel|supplies> 购买项目",
        "challenge pirate 1 2 1    清剿海盗挑战",
        "challenge smuggle 2 1 2   黑市走私挑战",
        "new                       重新开始新游戏并覆盖当前进度",
        "save                      手动保存",
        "exit                      保存并退出",
        "",
        "推荐上手顺序：guide -> missions -> accept <id> -> complete <id> -> train -> research propulsion -> upgrade -> plan trade 2h",
    ]
    .join("\n")
}

fn generate_mission(id: u32, board_tier: u32) -> Mission {
    let mut rng = rand::rng();
    let kinds = mission_kinds_for_tier(board_tier);
    let kind = *kinds.choose(&mut rng).expect("mission kind choices");
    generate_mission_by_kind(id, kind, board_tier)
}

fn generate_mission_board(start_id: u32, board_tier: u32) -> Vec<Mission> {
    let mut board = Vec::new();
    for (offset, kind) in mission_kinds_for_tier(board_tier).iter().enumerate() {
        board.push(generate_mission_by_kind(
            start_id + offset as u32,
            *kind,
            board_tier,
        ));
    }
    board
}

fn generate_mission_by_kind(id: u32, kind: MissionKind, board_tier: u32) -> Mission {
    let mut rng = rand::rng();
    let reward_bonus = (board_tier.saturating_sub(1) as i32) * 12;
    let (title, reward, risk, hours, faction) = match kind {
        MissionKind::Transport => (
            mission_title(kind, &mut rng),
            rng.random_range(72..=98) + reward_bonus,
            2,
            2,
            Faction::TradeUnion,
        ),
        MissionKind::Patrol => (
            mission_title(kind, &mut rng),
            rng.random_range(82..=118) + reward_bonus,
            3,
            3,
            Faction::Federation,
        ),
        MissionKind::PirateHunt => (
            mission_title(kind, &mut rng),
            rng.random_range(122..=166) + reward_bonus,
            5,
            4,
            Faction::Federation,
        ),
        MissionKind::Procurement => (
            mission_title(kind, &mut rng),
            rng.random_range(84..=124) + reward_bonus,
            3,
            3,
            Faction::FringeStation,
        ),
    };

    Mission {
        id,
        kind,
        title,
        reward,
        risk,
        duration_hours: hours,
        status: MissionStatus::Available,
        faction,
    }
}

fn parse_plan_kind(kind: &str) -> Result<PlanKind> {
    match kind {
        "trade" => Ok(PlanKind::Trade),
        "patrol" => Ok(PlanKind::Patrol),
        "salvage" => Ok(PlanKind::Salvage),
        "training" => Ok(PlanKind::Training),
        _ => bail!("挂机类型只支持 trade / patrol / salvage / training"),
    }
}

fn parse_duration(raw: &str) -> Result<i64> {
    let Some(hours) = raw.strip_suffix('h') else {
        bail!("时长格式必须是类似 2h / 4h / 6h");
    };
    let parsed_hours = hours.parse::<i64>()?;
    if !(1..=24).contains(&parsed_hours) {
        bail!("挂机时长必须在 1h~24h 之间");
    }
    Ok(parsed_hours * 3600)
}

fn mission_title(kind: MissionKind, rng: &mut impl Rng) -> String {
    let titles: &[&str] = match kind {
        MissionKind::Transport => &[
            "将医疗物资送往近地轨道站",
            "为边境医院转运低温药剂",
            "护送工业零件抵达货运栈桥",
            "替商盟运送紧急补给箱",
        ],
        MissionKind::Patrol => &[
            "巡查边境航线并回报异常活动",
            "护送民用采矿艇通过碎石带",
            "检查外环中继站附近的陌生信号",
            "在贸易走廊执行短程护航",
        ],
        MissionKind::PirateHunt => &[
            "追踪并压制小股海盗",
            "清剿伏击商船的边境匪帮",
            "拦截失联航道上的海盗侦察艇",
            "围堵逃向黑市节点的武装快艇",
        ],
        MissionKind::Procurement => &[
            "替边境站采买紧缺零件",
            "为维修船坞搜集缺失的反应堆阀门",
            "给殖民前哨筹措应急燃料棒",
            "替自治站补齐断货的传感器组件",
        ],
    };

    titles
        .choose(rng)
        .expect("mission title choices")
        .to_string()
}

fn mission_board_tier(state: &GameState) -> u32 {
    let rep_bonus = state
        .reputations
        .iter()
        .filter(|rep| rep.value >= 12)
        .count() as u32;
    (state.ship.upgrade_tier + rep_bonus).clamp(1, 3)
}

fn mission_kinds_for_tier(board_tier: u32) -> &'static [MissionKind] {
    match board_tier {
        1 => &[
            MissionKind::Transport,
            MissionKind::Patrol,
            MissionKind::Procurement,
        ],
        2 | 3 => &[
            MissionKind::Transport,
            MissionKind::Patrol,
            MissionKind::Procurement,
            MissionKind::PirateHunt,
        ],
        _ => &[
            MissionKind::Transport,
            MissionKind::Patrol,
            MissionKind::Procurement,
        ],
    }
}

fn board_unlock_hint(state: &GameState) -> &'static str {
    match mission_board_tier(state) {
        1 => "基础民用任务，需升级飞船或提高声望以解锁清剿海盗",
        2 => "已开放高风险任务与更高报酬",
        3 => "高级任务板，奖励上浮",
        _ => "基础任务",
    }
}

fn should_offer_starter_mission(state: &GameState) -> bool {
    !has_finished_any_mission(state)
}

fn has_finished_any_mission(state: &GameState) -> bool {
    state.history.iter().any(|event| {
        matches!(
            event.kind,
            EventKind::MissionCompleted | EventKind::MissionFailed
        )
    })
}

fn starter_mission(id: u32) -> Mission {
    Mission {
        id,
        kind: MissionKind::Transport,
        title: "新手委托：向近地轨道站送一批常规补给".to_string(),
        reward: 76,
        risk: 1,
        duration_hours: 2,
        status: MissionStatus::Available,
        faction: Faction::TradeUnion,
    }
}

fn growth_hint_text(state: &GameState) -> String {
    if state.ship.hull < state.ship.max_hull {
        return "可执行：`repair` 修好飞船，再决定是 `train` 还是 `upgrade`。".to_string();
    }
    if state.player.credits >= 200 && state.ship.upgrade_tier < 3 {
        return "可执行：`upgrade` 提升飞船；如果想先降消耗，输入 `research propulsion`。".to_string();
    }
    if state.player.credits >= 175 && state.research.propulsion == 0 {
        return "可执行：`research propulsion` 先把推进研发点起来，后面更省燃料。".to_string();
    }
    if state.player.credits >= 135 {
        return "可执行：`train` 提升现有船员，或输入 `recruits` 看有没有值得招募的人才。".to_string();
    }
    if state.player.fuel <= 3 || state.player.supplies <= 3 {
        return "可执行：`buy fuel` / `buy supplies` 补齐资源，再继续接任务。".to_string();
    }
    "可执行：继续 `missions` 接单赚钱，或下线前 `plan trade 2h`。".to_string()
}

fn research_summary(state: &GameState) -> String {
    format!(
        "推进 Lv{} / 后勤 Lv{} / 战术 Lv{}",
        state.research.propulsion, state.research.logistics, state.research.tactics
    )
}

fn research_label(field: &str) -> &'static str {
    match field {
        "propulsion" => "推进",
        "logistics" => "后勤",
        "tactics" => "战术",
        _ => "未知",
    }
}

fn research_level(state: &GameState, field: &str) -> u8 {
    match field {
        "propulsion" => state.research.propulsion,
        "logistics" => state.research.logistics,
        "tactics" => state.research.tactics,
        _ => 0,
    }
}

fn research_upgrade_cost(level: u8) -> (i32, i32) {
    (90 + i32::from(level) * 70, 1 + i32::from(level))
}

fn reputation_rank(value: i32) -> &'static str {
    match value {
        i if i <= -10 => "通缉",
        -9..=-1 => "可疑",
        0..=9 => "普通",
        10..=19 => "可靠",
        _ => "盟友",
    }
}

fn adjust_reputation(state: &mut GameState, faction: Faction, delta: i32) -> ReputationChange {
    if let Some(rep) = state
        .reputations
        .iter_mut()
        .find(|reputation| reputation.faction == faction)
    {
        rep.value += delta;
    }
    ReputationChange { faction, delta }
}

fn crew_total_skill(state: &GameState) -> i32 {
    state.player.crew.iter().map(|member| member.skill).sum()
}

fn apply_training(state: &mut GameState, hours: i32) {
    let sessions = (hours.max(1) / 2).max(1) + i32::from(state.research.tactics);
    for member in &mut state.player.crew {
        member.skill += sessions;
    }
}

fn mission_resource_cost(state: &GameState, kind: &MissionKind) -> (i32, i32) {
    let (fuel, supplies) = match kind {
        MissionKind::Transport => (2, 1),
        MissionKind::Patrol => (2, 2),
        MissionKind::PirateHunt => (3, 2),
        MissionKind::Procurement => (2, 2),
    };
    apply_research_resource_discount(state, fuel, supplies)
}

fn mission_loadout_bonus(state: &GameState, kind: &MissionKind) -> i32 {
    match (state.ship.loadout, kind) {
        (Loadout::Combat, MissionKind::Patrol | MissionKind::PirateHunt) => 3,
        (Loadout::Cargo, MissionKind::Transport | MissionKind::Procurement) => 3,
        _ => 0,
    }
}

fn mission_loadout_reward_bonus(state: &GameState, kind: &MissionKind) -> i32 {
    match (state.ship.loadout, kind) {
        (Loadout::Combat, MissionKind::Patrol | MissionKind::PirateHunt) => 12,
        (Loadout::Cargo, MissionKind::Transport | MissionKind::Procurement) => 10,
        _ => 0,
    }
}

fn logistics_reward_bonus(state: &GameState, kind: &MissionKind) -> i32 {
    match kind {
        MissionKind::Transport | MissionKind::Procurement => i32::from(state.research.logistics) * 6,
        _ => 0,
    }
}

fn plan_resource_cost(state: &GameState, kind: PlanKind, hours: i32) -> (i32, i32) {
    let blocks = (hours.max(1) + 1) / 2;
    let (fuel, supplies) = match kind {
        PlanKind::Trade => (blocks * 2, blocks),
        PlanKind::Patrol => (blocks * 2, blocks * 2),
        PlanKind::Salvage => (blocks * 2, blocks * 2),
        PlanKind::Training => (0, blocks),
    };
    apply_research_resource_discount(state, fuel, supplies)
}

fn challenge_resource_cost(state: &GameState, kind: &str) -> Result<(i32, i32)> {
    let base = match kind {
        "pirate" => (3, 2),
        "smuggle" => (2, 2),
        _ => bail!("挑战类型只支持 pirate 或 smuggle"),
    };
    Ok(apply_research_resource_discount(state, base.0, base.1))
}

fn challenge_loadout_bonus(state: &GameState, kind: &str) -> i32 {
    match (state.ship.loadout, kind) {
        (Loadout::Combat, "pirate") => 3,
        (Loadout::Cargo, "smuggle") => 3,
        _ => 0,
    }
}

fn challenge_research_bonus(state: &GameState, kind: &str) -> i32 {
    match kind {
        "pirate" | "smuggle" => i32::from(state.research.tactics) * 2,
        _ => 0,
    }
}

fn apply_research_resource_discount(
    state: &GameState,
    fuel_cost: i32,
    supplies_cost: i32,
) -> (i32, i32) {
    let reduced_fuel = (fuel_cost - i32::from(state.research.propulsion)).max(0);
    let reduced_supplies = (supplies_cost - i32::from(state.research.logistics)).max(0);
    (reduced_fuel, reduced_supplies)
}

fn ensure_resources(state: &GameState, fuel_cost: i32, supplies_cost: i32) -> Result<()> {
    if state.player.fuel < fuel_cost {
        bail!("燃料不足，需要 {fuel_cost}，当前只有 {}", state.player.fuel);
    }
    if state.player.supplies < supplies_cost {
        bail!("补给不足，需要 {supplies_cost}，当前只有 {}", state.player.supplies);
    }
    Ok(())
}

fn apply_resource_delta(state: &mut GameState, fuel_delta: i32, supplies_delta: i32) {
    state.player.fuel = (state.player.fuel + fuel_delta).max(0);
    state.player.supplies = (state.player.supplies + supplies_delta).max(0);
}

fn push_history(
    state: &mut GameState,
    kind: EventKind,
    summary: String,
    credits_delta: i32,
    hull_delta: i32,
    fuel_delta: i32,
    supplies_delta: i32,
    reputation_changes: Vec<ReputationChange>,
) {
    state.history.push(HistoryEvent {
        timestamp: now_ts(),
        kind,
        summary,
        credits_delta,
        hull_delta,
        fuel_delta,
        supplies_delta,
        reputation_changes,
    });
    if state.history.len() > 256 {
        let excess = state.history.len() - 256;
        state.history.drain(0..excess);
    }
}

fn now_ts() -> i64 {
    OffsetDateTime::now_utc().unix_timestamp()
}

fn pirate_challenge_variants() -> &'static [[ChallengeScene; 3]] {
    &[
        [
            (
                "边境雷达发现可疑信号",
                [2, 0, -1],
                "1 追踪 2 绕行 3 伪装等待",
            ),
            (
                "海盗舰发起通讯干扰",
                [0, 2, -2],
                "1 强行突破 2 校准频段 3 保持静默",
            ),
            ("交火窗口出现", [2, 1, -3], "1 集火 2 稳扎稳打 3 赌命冲锋"),
        ],
        [
            (
                "侦察无人机锁定了一艘改装货船",
                [2, 1, -2],
                "1 贴近扫描 2 远程跟踪 3 立刻开火",
            ),
            (
                "对方释放诱饵信标试图分散火控",
                [1, 2, -2],
                "1 切手动瞄准 2 重设识别库 3 全武器齐射",
            ),
            (
                "海盗准备跳跃撤离",
                [2, 0, -3],
                "1 打引擎 2 保持压制 3 冒险登船",
            ),
        ],
        [
            (
                "一支商船队报告遭遇尾随",
                [1, 2, -1],
                "1 诱敌出洞 2 贴身护航 3 关闭识别信标",
            ),
            (
                "伏击舰从陨石阴影中冒出",
                [2, 0, -2],
                "1 提前转向 2 正面接敌 3 抛弃货柜诱敌",
            ),
            (
                "战场残骸遮蔽了传感器",
                [1, 2, -3],
                "1 开探照阵列 2 拉远距离 3 盲射推进",
            ),
        ],
    ]
}

fn smuggle_challenge_variants() -> &'static [[ChallengeScene; 3]] {
    &[
        [
            (
                "黑市联系人要求临时改道",
                [1, 2, -2],
                "1 压速潜行 2 借民航航道 3 直接冲线",
            ),
            (
                "联邦抽检窗口开启",
                [0, 2, -3],
                "1 伪造货单 2 贿赂检查官 3 强制跳跃",
            ),
            (
                "交货时对方临时压价",
                [2, 0, -2],
                "1 坚持原价 2 接受降价 3 亮明武器",
            ),
        ],
        [
            (
                "接头人改成在废弃船坞交易",
                [2, 1, -2],
                "1 按约前往 2 先派无人机侦察 3 改走公开码头",
            ),
            (
                "巡逻艇突然要求登船核验",
                [1, 2, -3],
                "1 交假舱单 2 先递封口费 3 直接加速脱离",
            ),
            (
                "买家要求拆分货物分批交付",
                [2, 0, -1],
                "1 分批走单 2 一口价甩卖 3 改找下一家",
            ),
        ],
        [
            (
                "黑市频道传来新的安检避让路线",
                [1, 2, -2],
                "1 相信情报 2 交叉验证后再走 3 无视继续前进",
            ),
            (
                "补给仓出现可疑追踪标签",
                [2, 1, -2],
                "1 立刻拆除 2 转移到诱饵箱 3 佯装不知",
            ),
            (
                "交割现场出现第三方中间商截胡",
                [2, 0, -3],
                "1 只认原买家 2 价高者得 3 举枪震慑",
            ),
        ],
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plan_duration_parser_works() {
        assert_eq!(parse_duration("6h").unwrap(), 21600);
        assert!(parse_duration("30m").is_err());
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
        set_plan(&mut state, "trade", "2h").unwrap();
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
            started_at: OffsetDateTime::now_utc().unix_timestamp(),
            duration_secs: 7200,
            expected_risk: 1,
        });
        state.last_exit_at = Some(OffsetDateTime::now_utc().unix_timestamp() - 7200);
        let report = settle_offline_progress(&mut state).unwrap();
        assert!(report.contains("训练完成"));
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
        assert!(state
            .missions
            .iter()
            .any(|mission| mission.title.contains("新手委托") && mission.risk == 1));
    }

    #[test]
    fn next_step_prioritizes_completing_accepted_mission() {
        let mut state = new_game();
        let mission_id = state.missions[0].id;
        accept_mission(&mut state, mission_id).unwrap();
        let output = next_step_text(&state);
        assert!(output.contains(&format!("complete {}", mission_id)));
    }

    #[test]
    fn accept_mission_includes_followup_hint() {
        let mut state = new_game();
        let mission_id = state.missions[0].id;
        let output = accept_mission(&mut state, mission_id).unwrap();
        assert!(output.contains(&format!("complete {}", mission_id)));
        assert!(output.contains("next"));
    }

    #[test]
    fn complete_mission_includes_next_hint() {
        let mut state = new_game();
        state.ship.firepower = 40;
        state.ship.engine = 30;
        state.player.fuel = 20;
        state.player.supplies = 20;
        let mission_id = state.missions[0].id;
        accept_mission(&mut state, mission_id).unwrap();
        let output = complete_mission(&mut state, mission_id).unwrap();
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
        accept_mission(&mut state, mission_id).unwrap();
        assert!(complete_mission(&mut state, mission_id).is_err());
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
            status: MissionStatus::Accepted,
            faction: Faction::TradeUnion,
        }];

        let result = complete_mission(&mut state, 99).unwrap();
        assert!(result.contains("触发商盟委托"));
        assert!(state.player.credits >= 105);
    }
}
