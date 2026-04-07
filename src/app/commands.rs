use std::path::Path;

use anyhow::Result;
use time::OffsetDateTime;

use crate::game::{
    accept_mission, assign_battle_crew, buy_item, clear_dev_battle, clear_plan, combat_text,
    complete_mission, configure_sortie, contracts_view_text, crew_text, dev_panel_text,
    faction_report_text, fit_text, help_text, loadout_text, mission_log_text, missions_text,
    new_game, next_step_text, play_challenge, recruit_candidate, recruits_text,
    refresh_contract_board, refresh_recruits, repair_ship, research_text, resolve_battle_command,
    set_battle_fit, set_loadout, set_plan, set_time_scale, shop_text, sortie_text,
    start_dev_battle, start_pirate_battle, status_text, talk_text, tick_time, train_crew,
    upgrade_research, upgrade_ship, visit_recruit, weekly_report_text,
};
use crate::model::GameState;
use crate::storage::save_game;

const KNOWN_COMMANDS: &[&str] = &[
    "help",
    "guide",
    "next",
    "status",
    "dev",
    "combat",
    "fit",
    "assign",
    "retreat",
    "missions",
    "crew",
    "sortie",
    "talk",
    "recruits",
    "visit",
    "recruit",
    "contracts",
    "research",
    "report",
    "loadout",
    "log",
    "accept",
    "complete",
    "plan",
    "speed",
    "tick",
    "shop",
    "repair",
    "upgrade",
    "train",
    "buy",
    "challenge",
    "new",
    "save",
    "restart",
    "exit",
];

pub(crate) enum CommandFlow {
    Continue(Result<String>),
    Restart,
    Exit,
}

pub(crate) enum PostAction {
    Exit,
    Restart,
}

pub(crate) fn handle_command(
    trimmed: &str,
    state: &mut GameState,
    save_path: &Path,
) -> Result<CommandFlow> {
    let mut parts = trimmed.split_whitespace();
    let Some(raw_command) = parts.next() else {
        return Ok(CommandFlow::Continue(Ok(String::new())));
    };
    let args: Vec<&str> = parts.collect();
    let command = canonical_command(raw_command);

    if state.active_battle.is_some()
        && !matches!(
            command,
            "help" | "combat" | "retreat" | "save" | "restart" | "exit"
        )
    {
        return Ok(CommandFlow::Continue(Err(anyhow::anyhow!(
            "战斗中无法执行普通命令。当前战斗会自动演算，只保留 `retreat` 作为止损。"
        ))));
    }

    let output = match command {
        "help" | "?" => Ok(help_text()),
        "guide" => Ok(crate::game::quickstart_text()),
        "next" => Ok(next_step_text(state)),
        "dev" => {
            if args.is_empty() {
                Ok(dev_panel_text(state))
            } else if !state.dev_mode {
                Err(anyhow::anyhow!("当前不是开发模式，`dev` 子命令不可用"))
            } else if args.len() == 1 && args[0] == "battle" {
                start_dev_battle(state)
            } else if args.len() == 2 && args[0] == "battle" && args[1] == "clear" {
                clear_dev_battle(state)
            } else {
                Err(anyhow::anyhow!("用法：dev | dev battle | dev battle clear"))
            }
        }
        "combat" => Ok(combat_text(state)),
        "fit" => match args.as_slice() {
            [] => Ok(fit_text(state)),
            [field, value] => set_battle_fit(state, field, value),
            _ => Err(anyhow::anyhow!(
                "用法：fit <weapon|defense|tactic|retreat> <value>"
            )),
        },
        "assign" => match args.as_slice() {
            [slot, target] => assign_battle_crew(state, slot, target),
            _ => Err(anyhow::anyhow!(
                "用法：assign <gunnery|engineering|ewar> <名字|clear>"
            )),
        },
        "retreat" if state.active_battle.is_some() => resolve_battle_command(state, command),
        "new" => {
            *state = new_game();
            save_game(save_path, state)?;
            Ok("已创建新游戏并覆盖当前存档。".to_string())
        }
        "status" => Ok(status_text(state)),
        "crew" => Ok(crew_text(state)),
        "sortie" => match args.as_slice() {
            [] => Ok(sortie_text(state)),
            [action] => configure_sortie(state, Some(action), None),
            [action, target] => configure_sortie(state, Some(action), Some(target)),
            _ => Err(anyhow::anyhow!(
                "用法：sortie | sortie add <名字> | sortie remove <名字> | sortie clear | sortie auto"
            )),
        },
        "talk" => Ok(talk_text(state, args.first().copied())?),
        "recruits" => {
            if args.len() == 1 && args[0] == "refresh" {
                Ok(refresh_recruits(state))
            } else {
                Ok(recruits_text(state))
            }
        }
        "visit" => match args.first().copied() {
            Some(target) => visit_recruit(state, target),
            None => Err(anyhow::anyhow!("用法：visit <id|all>")),
        },
        "recruit" => match parse_u32_arg(args.first().copied(), "人才 id") {
            Ok(id) => recruit_candidate(state, id),
            Err(error) => Err(error),
        },
        "contracts" => {
            if args.len() == 1 && args[0] == "refresh" {
                Ok(refresh_contract_board(state))
            } else {
                Ok(contracts_view_text(state))
            }
        }
        "research" => {
            if let Some(field) = args.first().copied() {
                upgrade_research(state, field)
            } else {
                Ok(research_text(state))
            }
        }
        "loadout" => {
            if let Some(raw) = args.first().copied() {
                set_loadout(state, raw)
            } else {
                Ok(loadout_text(state))
            }
        }
        "report" => {
            if args.len() == 1 && args[0] == "week" {
                Ok(weekly_report_text(state))
            } else if args.len() == 1 && args[0] == "faction" {
                Ok(faction_report_text(state))
            } else {
                Err(anyhow::anyhow!("用法：report <week|faction>"))
            }
        }
        "missions" => Ok(missions_text(state)),
        "log" => Ok(mission_log_text(state)),
        "accept" => match parse_u32_arg(args.first().copied(), "任务 id") {
            Ok(id) => accept_mission(state, id),
            Err(error) => Err(error),
        },
        "complete" => match parse_u32_arg(args.first().copied(), "任务 id") {
            Ok(id) => complete_mission(state, id),
            Err(error) => Err(error),
        },
        "plan" => {
            if args.len() == 1 && args[0] == "clear" {
                clear_plan(state)
            } else if args.len() == 1 {
                set_plan(state, args[0], None)
            } else if args.len() == 2 {
                set_plan(state, args[0], Some(args[1]))
            } else {
                Err(anyhow::anyhow!(
                    "用法：plan <trade|patrol|salvage|training|oddjob|patch|refuel|resupply> 或 plan clear"
                ))
            }
        }
        "speed" => match args.first().copied() {
            Some(raw) => set_time_scale(state, raw),
            None => Err(anyhow::anyhow!("用法：speed <1x|10x|60x|600x|3600x>")),
        },
        "tick" => match args.first().copied() {
            Some(raw) => tick_time(state, raw),
            None => Err(anyhow::anyhow!("用法：tick <30s|10m|2h>")),
        },
        "shop" => Ok(shop_text()),
        "repair" => repair_ship(state),
        "upgrade" => upgrade_ship(state),
        "train" => train_crew(state),
        "buy" => match args.first().copied() {
            Some(item) => buy_item(state, item),
            None => Err(anyhow::anyhow!("用法：buy <crew|ship|fuel|supplies>")),
        },
        "challenge" => {
            if args.len() == 1 && args[0] == "pirate" {
                start_pirate_battle(state)
            } else if args.len() < 4 {
                Err(anyhow::anyhow!(
                    "用法：challenge pirate 或 challenge smuggle <1-3> <1-3> <1-3>"
                ))
            } else {
                let picks: Vec<String> = args[1..].iter().map(|part| (*part).to_string()).collect();
                play_challenge(state, args[0], &picks)
            }
        }
        "save" => {
            save_game(save_path, state)?;
            Ok("存档已保存。".to_string())
        }
        "restart" => {
            state.last_exit_at = Some(OffsetDateTime::now_utc().unix_timestamp());
            save_game(save_path, state)?;
            return Ok(CommandFlow::Restart);
        }
        "exit" => {
            state.last_exit_at = Some(OffsetDateTime::now_utc().unix_timestamp());
            save_game(save_path, state)?;
            return Ok(CommandFlow::Exit);
        }
        _ => Err(anyhow::anyhow!(unknown_command_message(raw_command))),
    };

    Ok(CommandFlow::Continue(output))
}

fn parse_u32_arg(raw: Option<&str>, label: &str) -> Result<u32> {
    let Some(raw) = raw else {
        anyhow::bail!("缺少参数：{label}，输入 `help` 查看对应命令格式");
    };
    raw.parse::<u32>()
        .map_err(|_| anyhow::anyhow!("参数 `{raw}` 不是有效数字，输入 `help` 查看正确格式"))
}

fn canonical_command(raw: &str) -> &str {
    match raw {
        "h" => "help",
        "n" => "next",
        "s" | "stat" => "status",
        "mission" => "missions",
        "contract" => "contracts",
        "recruits" => "recruits",
        "rep" => "report",
        "u" => "upgrade",
        "q" | "quit" => "exit",
        _ => raw,
    }
}

fn unknown_command_message(raw: &str) -> String {
    let suggestion = KNOWN_COMMANDS
        .iter()
        .map(|candidate| (*candidate, edit_distance(raw, candidate)))
        .min_by_key(|(_, distance)| *distance)
        .filter(|(_, distance)| *distance <= 3)
        .map(|(candidate, _)| candidate);

    match suggestion {
        Some(candidate) => format!(
            "未知命令 `{raw}`。你是不是想输入 `{candidate}`？输入 `next` 看当前推荐，或输入 `help` 查看完整命令。"
        ),
        None => format!("未知命令 `{raw}`。输入 `next` 看当前推荐，或输入 `help` 查看完整命令。"),
    }
}

fn edit_distance(a: &str, b: &str) -> usize {
    let a_chars: Vec<char> = a.chars().collect();
    let b_chars: Vec<char> = b.chars().collect();
    let mut dp = vec![vec![0usize; b_chars.len() + 1]; a_chars.len() + 1];

    for (i, row) in dp.iter_mut().enumerate() {
        row[0] = i;
    }
    for j in 0..=b_chars.len() {
        dp[0][j] = j;
    }

    for i in 1..=a_chars.len() {
        for j in 1..=b_chars.len() {
            let cost = usize::from(a_chars[i - 1] != b_chars[j - 1]);
            dp[i][j] = (dp[i - 1][j] + 1)
                .min(dp[i][j - 1] + 1)
                .min(dp[i - 1][j - 1] + cost);
        }
    }

    dp[a_chars.len()][b_chars.len()]
}

pub(crate) fn command_completions(input: &str) -> Vec<&'static str> {
    let trimmed = input.trim_start();
    if trimmed.contains(' ') {
        return Vec::new();
    }
    if trimmed.is_empty() {
        return KNOWN_COMMANDS.to_vec();
    }

    let mut prefix_matches = KNOWN_COMMANDS
        .iter()
        .copied()
        .filter(|command| command.starts_with(trimmed))
        .collect::<Vec<_>>();
    if !prefix_matches.is_empty() {
        return prefix_matches;
    }

    prefix_matches = KNOWN_COMMANDS
        .iter()
        .copied()
        .filter(|command| edit_distance(trimmed, command) <= 3)
        .collect::<Vec<_>>();
    prefix_matches.sort_by_key(|command| edit_distance(trimmed, command));
    prefix_matches
}

pub(crate) fn complete_input(input: &str) -> Option<String> {
    let trimmed = input.trim_start();
    if trimmed.is_empty() || trimmed.contains(' ') {
        return None;
    }

    let matches = command_completions(trimmed);
    if matches.is_empty() {
        return None;
    }
    if matches.len() == 1 {
        return Some(matches[0].to_string());
    }

    let common_prefix = longest_common_prefix(&matches);
    if common_prefix.len() > trimmed.len() {
        Some(common_prefix)
    } else {
        None
    }
}

pub(crate) fn suggestion_text(input: &str) -> Option<String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Some("建议: help, next, missions, status".to_string());
    }

    let matches = command_completions(trimmed);
    if matches.is_empty() {
        return None;
    }

    let preview = matches.into_iter().take(4).collect::<Vec<_>>().join("  ");
    Some(format!("建议: {preview}"))
}

fn longest_common_prefix(items: &[&str]) -> String {
    let Some(first) = items.first() else {
        return String::new();
    };

    let mut prefix = (*first).to_string();
    for item in items.iter().skip(1) {
        while !item.starts_with(&prefix) {
            prefix.pop();
            if prefix.is_empty() {
                return prefix;
            }
        }
    }
    prefix
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aliases_map_to_canonical_commands() {
        assert_eq!(canonical_command("q"), "exit");
        assert_eq!(canonical_command("mission"), "missions");
        assert_eq!(canonical_command("rep"), "report");
    }

    #[test]
    fn unknown_command_suggests_nearest_match() {
        let message = unknown_command_message("misions");
        assert!(message.contains("missions"));
    }

    #[test]
    fn parse_u32_arg_returns_user_facing_error() {
        let error = parse_u32_arg(Some("x"), "任务 id").unwrap_err().to_string();
        assert!(error.contains("不是有效数字"));
    }

    #[test]
    fn complete_input_expands_unique_prefix() {
        assert_eq!(complete_input("mis").as_deref(), Some("missions"));
    }

    #[test]
    fn command_completions_falls_back_to_nearby_matches() {
        let suggestions = command_completions("misions");
        assert!(suggestions.contains(&"missions"));
    }
}
