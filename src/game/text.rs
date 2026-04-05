use anyhow::{Result, bail};

use crate::model::{GameState, Loadout, Mission, MissionStatus};

use super::contracts::{contracts_brief_lines, contracts_text};

pub(crate) fn status_text(state: &GameState) -> String {
    let plan = match &state.active_plan {
        Some(plan) => format!(
            "{}，{}，累计 {}，下一次结算 {} 后",
            plan.kind.label(),
            super::background_rate_text(state, plan),
            super::background_total_text(plan),
            super::format_duration(
                (super::plan_next_tick_at(plan) - super::game_now_ts(state)).max(0)
            )
        ),
        None => "无".to_string(),
    };

    let accepted: Vec<String> = state
        .missions
        .iter()
        .filter(|mission| {
            matches!(
                mission.status,
                MissionStatus::Accepted | MissionStatus::ReadyToTurnIn
            )
        })
        .map(|mission| super::mission_brief_line(state, mission))
        .collect();

    let mut lines = vec![
        "== 当前状态 ==".to_string(),
        format!("舰长：{}", state.player.name),
        format!("资金：{} cr", state.player.credits),
        format!("燃料：{}/{}", state.player.fuel, super::max_fuel(state)),
        format!(
            "补给：{}/{}",
            state.player.supplies,
            super::max_supplies(state)
        ),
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
        format!("船员总技能：{}", super::crew_total_skill(state)),
        format!("研发：{}", super::research_summary(state)),
        format!("任务板等级：{}", super::mission_board_tier(state)),
        format!("挂机计划：{}", plan),
        format!(
            "时钟：{}{}",
            if state.dev_mode {
                "开发模式 | "
            } else {
                ""
            },
            super::time_scale_label(state.time_scale)
        ),
    ];
    lines.extend(contracts_brief_lines(state));
    lines.extend(["声望：".to_string()]);

    for rep in &state.reputations {
        lines.push(format!(
            "  {}: {} ({})",
            rep.faction.label(),
            rep.value,
            super::reputation_rank(rep.value)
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

pub(crate) fn dev_panel_text(state: &GameState) -> String {
    let mut lines = vec![
        "== 开发面板 ==".to_string(),
        format!("开发模式：{}", if state.dev_mode { "开启" } else { "关闭" }),
        format!("时间倍率：{}", super::time_scale_label(state.time_scale)),
        format!("真实时间戳：{}", super::real_now_ts()),
        format!("游戏时间戳：{}", super::game_now_ts(state)),
        format!("时间偏移：{}s", state.time_offset_secs),
        format!(
            "最近 tick：{}",
            state
                .last_tick_at
                .map_or_else(|| "无".to_string(), |ts| ts.to_string())
        ),
    ];

    match &state.active_plan {
        Some(plan) => lines.push(format!(
            "后台计划：{} | started_at={} | last_processed_at={} | {} | 累计 {} | 下次 {}",
            plan.kind.label(),
            plan.started_at,
            plan.last_processed_at,
            super::background_rate_text(state, plan),
            super::background_total_text(plan),
            super::format_duration(
                (super::plan_next_tick_at(plan) - super::game_now_ts(state)).max(0)
            )
        )),
        None => lines.push("后台计划：无".to_string()),
    }

    let active_missions: Vec<&Mission> = state
        .missions
        .iter()
        .filter(|mission| {
            matches!(
                mission.status,
                MissionStatus::Accepted | MissionStatus::ReadyToTurnIn
            )
        })
        .collect();
    if active_missions.is_empty() {
        lines.push("前台任务：无".to_string());
    } else {
        for mission in active_missions {
            lines.push(format!(
                "前台任务：#{} {} | {} | accepted_at={} | 剩余 {}",
                mission.id,
                mission.title,
                mission.status.label(),
                mission
                    .accepted_at
                    .map_or_else(|| "无".to_string(), |ts| ts.to_string()),
                super::mission_remaining_text(state, mission)
            ));
        }
    }

    lines.join("\n")
}

pub(crate) fn quickstart_text() -> String {
    [
        "== 新手引导 ==",
        "1. 先输入 `next`，看系统按你当前局面推荐做什么。",
        "2. 输入 `missions` 查看任务板，先接一单低风险任务。",
        "3. 输入 `accept <id>` 接任务，资源会立刻扣除，任务到时自动结算。",
        "4. 如果资金、燃料、补给或船体吃紧，可先启动对应后台恢复工种慢慢回升。",
        "5. 赚到第一笔钱后，优先尝试 `upgrade`、`buy crew` 或 `train` 提升能力。",
        "6. 后台工作用 `plan trade`、`plan salvage`、`plan training`，或恢复型工种启动，系统会按时间片持续结算。",
        "7. 有余钱后试试 `research propulsion` 或 `research tactics`，先把基础研发铺起来。",
        "8. 想冲高收益时，用 `challenge pirate 1 2 1` 或 `challenge smuggle 2 1 2` 体验主动挑战。",
    ]
    .join("\n")
}

pub(crate) fn next_step_text(state: &GameState) -> String {
    let mut lines = vec!["== 当前建议 ==".to_string()];

    if state.ship.hull < state.ship.max_hull / 2 && state.player.credits >= 20 {
        lines.push("飞船耐久偏低，建议先输入 `repair`，避免后续任务亏损扩大。".to_string());
    }

    if state.player.fuel <= 2 {
        lines.push(
            "燃料偏低，建议先输入 `plan refuel` 慢慢回升；有钱后再 `buy fuel` 补充更快。"
                .to_string(),
        );
    }
    if state.player.supplies <= 2 {
        lines.push(
            "补给偏低，建议先输入 `plan resupply` 慢慢回升；有钱后再 `buy supplies` 补充更快。"
                .to_string(),
        );
    }
    if state.player.credits <= 20 {
        lines.push("资金紧张，建议先输入 `plan oddjob` 做站内零工赚周转资金。".to_string());
    }

    let accepted: Vec<&Mission> = state
        .missions
        .iter()
        .filter(|mission| {
            matches!(
                mission.status,
                MissionStatus::Accepted | MissionStatus::ReadyToTurnIn
            )
        })
        .collect();
    if !accepted.is_empty() {
        lines.push("你手上有前台任务，先把这一单处理完会更稳。".to_string());
        for mission in accepted {
            lines.push(format!(
                "[{}] {} 仍在执行中，剩余 {}。",
                mission.kind.label(),
                mission.title,
                super::mission_remaining_text(state, mission)
            ));
            lines.push(
                "到时后会自动结算。期间可执行：`crew`、`research`、`shop`、`report week`。"
                    .to_string(),
            );
        }
        return lines.join("\n");
    }

    if super::has_finished_any_mission(state)
        && state.player.credits >= 200
        && state.ship.upgrade_tier < 3
    {
        lines.push("你已经攒到一笔钱，适合开始做成长投入。".to_string());
        lines.push(super::growth_hint_text(state));
        return lines.join("\n");
    }

    if super::has_finished_any_mission(state) && state.player.credits >= 90 {
        lines.push("可以开始补强队伍了。".to_string());
        lines.push(super::growth_hint_text(state));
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
    lines.push(
        "可执行：`missions` 看任务，`contracts` 看势力偏好，或启动 `plan trade`。".to_string(),
    );
    lines.push("想看完整命令输入 `help`，想看固定上手流程输入 `guide`。".to_string());
    lines.join("\n")
}

pub(crate) fn research_text(state: &GameState) -> String {
    let mut lines = vec![
        "== 舰队研发 ==".to_string(),
        format!("当前研发：{}", super::research_summary(state)),
        "propulsion  推进技术：降低多数行动的燃料消耗".to_string(),
        "logistics   后勤技术：降低补给消耗，并小幅提高货运类收益".to_string(),
        "tactics     战术技术：提高训练成效，并强化高风险行动把握".to_string(),
    ];

    for field in ["propulsion", "logistics", "tactics"] {
        let level = super::research_level(state, field);
        if level >= 3 {
            lines.push(format!("{field}: Lv{level}，已达到当前上限"));
        } else {
            let (credits, supplies) = super::research_upgrade_cost(level);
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

pub(crate) fn contracts_view_text(state: &GameState) -> String {
    contracts_text(state)
}

pub(crate) fn loadout_text(state: &GameState) -> String {
    [
        "== 出航配置 ==",
        &format!("当前配置：{}", state.ship.loadout.label()),
        "balanced  均衡配置，不偏科",
        "combat    强化战斗准备，利于巡逻/海盗挑战",
        "cargo     强化货运准备，利于运输/走私收益",
    ]
    .join("\n")
}

pub(crate) fn set_loadout(state: &mut GameState, raw: &str) -> Result<String> {
    if state.missions.iter().any(|mission| {
        matches!(
            mission.status,
            MissionStatus::Accepted | MissionStatus::ReadyToTurnIn
        )
    }) {
        bail!("前台任务执行中，暂时不能切换出航配置");
    }
    let loadout = match raw {
        "balanced" => Loadout::Balanced,
        "combat" => Loadout::Combat,
        "cargo" => Loadout::Cargo,
        _ => bail!("配置只支持 balanced / combat / cargo"),
    };
    state.ship.loadout = loadout;
    Ok(format!("已切换出航配置为：{}。", loadout.label()))
}

pub(crate) fn missions_text(state: &mut GameState) -> String {
    super::refill_missions(state);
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

    let active: Vec<&Mission> = state
        .missions
        .iter()
        .filter(|mission| mission.status == MissionStatus::Accepted)
        .collect();
    if !active.is_empty() {
        lines.push("".to_string());
        lines.push("当前前台任务：".to_string());
        for mission in active {
            lines.push(format!(
                "#{:02} [{}] {} | {}{}",
                mission.id,
                mission.kind.label(),
                mission.title,
                mission.status.label(),
                super::mission_timing_suffix(state, mission)
            ));
        }
    }

    if lines.len() == 1 {
        lines.push("暂无可接任务，输入 `missions` 前会自动补货。".to_string());
    } else {
        lines.push(format!(
            "任务板等级 {}：已解锁 {}。",
            super::mission_board_tier(state),
            super::board_unlock_hint(state)
        ));
    }

    lines.join("\n")
}

pub(crate) fn mission_log_text(state: &GameState) -> String {
    let mut lines = vec!["== 任务日志 ==".to_string()];
    for mission in &state.missions {
        if mission.status != MissionStatus::Available {
            lines.push(format!(
                "#{:02} [{}] {} | {}{}",
                mission.id,
                mission.kind.label(),
                mission.title,
                mission.status.label(),
                super::mission_timing_suffix(state, mission)
            ));
        }
    }

    if lines.len() == 1 {
        lines.push("暂无已接取或已完成任务。".to_string());
    }

    lines.join("\n")
}

pub(crate) fn shop_text() -> String {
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

pub(crate) fn help_text() -> String {
    [
        "== 可用命令 ==",
        "help / ?                  查看帮助",
        "guide                     查看新手引导",
        "next                      查看当前局面下推荐做什么",
        "status                    查看当前状态",
        "dev                       查看开发模式调试面板",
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
        "complete <id>             兼容旧存档；新任务会自动结算",
        "plan <trade|patrol|salvage|training|oddjob|patch|refuel|resupply>",
        "plan clear                停止后台工作",
        "speed <1x|10x|60x|600x|3600x> 仅开发模式：调整时间倍率",
        "tick <30s|10m|2h>         仅开发模式：手动推进游戏时间",
        "shop                      查看商店",
        "repair                    维修飞船",
        "upgrade                   升级飞船",
        "train                     花费 60 cr 训练现有船员",
        "buy <crew|ship|fuel|supplies> 购买项目",
        "challenge pirate 1 2 1    清剿海盗挑战",
        "challenge smuggle 2 1 2   黑市走私挑战",
        "new                       重新开始新游戏并覆盖当前进度",
        "save                      手动保存",
        "restart                   保存并重启当前游戏进程",
        "exit                      保存并退出",
        "",
        "推荐上手顺序：guide -> missions -> accept <id> -> 等待自动结算 -> train -> research propulsion -> upgrade -> plan trade",
    ]
    .join("\n")
}
