mod game;
mod model;
mod storage;

use std::io::{self, Write};
use std::path::Path;

use anyhow::Result;
use time::OffsetDateTime;

use crate::game::{
    accept_mission, buy_item, clear_plan, complete_mission, crew_text, help_text, mission_log_text,
    contracts_view_text, ensure_runtime_content, faction_report_text, loadout_text, missions_text,
    new_game, next_step_text, play_challenge, quickstart_text, refill_missions, recruits_text,
    recruit_candidate, refresh_contract_board, refresh_recruits, repair_ship, research_text,
    set_loadout, set_plan, settle_offline_progress, shop_text, status_text, talk_text, train_crew,
    upgrade_research, upgrade_ship, visit_recruit, weekly_report_text,
};
use crate::storage::{SAVE_PATH, load_game, restore_primary_save, save_game};

fn main() -> Result<()> {
    println!("星际舰长 CLI 原型");
    println!("输入 `guide` 查看上手流程，输入 `help` 查看完整命令。");

    let save_path = Path::new(SAVE_PATH);
    let mut is_new_game = false;
    let mut state = match load_game(save_path) {
        Ok(outcome) => {
            let mut loaded = outcome.state;
            if let Some(report) = settle_offline_progress(&mut loaded) {
                println!("{report}");
            }
            ensure_runtime_content(&mut loaded);
            if outcome.recovered_from_backup {
                println!("主存档损坏，已自动从备份恢复。");
                restore_primary_save(save_path, &loaded)?;
            }
            println!("已载入存档。");
            loaded
        }
        Err(error) => {
            println!("未读取到可用存档：{error}");
            println!("已创建新游戏。");
            is_new_game = true;
            new_game()
        }
    };

    println!(
        "欢迎回来，舰长。你的起始资金为 {} cr。",
        state.player.credits
    );
    if is_new_game {
        println!("{}", quickstart_text());
    }
    println!("{}", status_text(&state));
    println!("输入 `next` 可查看当前局面下推荐做什么。");

    loop {
        print!("\n> ");
        io::stdout().flush()?;

        let mut input = String::new();
        io::stdin().read_line(&mut input)?;
        let trimmed = input.trim();
        if trimmed.is_empty() {
            continue;
        }

        let mut parts = trimmed.split_whitespace();
        let Some(raw_command) = parts.next() else {
            continue;
        };
        let args: Vec<&str> = parts.collect();
        let command = canonical_command(raw_command);

        let output = match command {
            "help" | "?" => Ok(help_text()),
            "guide" => Ok(quickstart_text()),
            "next" => Ok(next_step_text(&state)),
            "new" => {
                state = new_game();
                save_game(save_path, &state)?;
                Ok("已创建新游戏并覆盖当前存档。".to_string())
            }
            "status" => Ok(status_text(&state)),
            "crew" => Ok(crew_text(&state)),
            "talk" => Ok(talk_text(&state, args.first().copied())?),
            "recruits" => {
                if args.len() == 1 && args[0] == "refresh" {
                    Ok(refresh_recruits(&mut state))
                } else {
                    Ok(recruits_text(&state))
                }
            }
            "visit" => {
                match args.first().copied() {
                    Some(target) => visit_recruit(&state, target),
                    None => Err(anyhow::anyhow!("用法：visit <id|all>")),
                }
            }
            "recruit" => {
                match parse_u32_arg(args.first().copied(), "人才 id") {
                    Ok(id) => recruit_candidate(&mut state, id),
                    Err(error) => Err(error),
                }
            }
            "contracts" => {
                if args.len() == 1 && args[0] == "refresh" {
                    Ok(refresh_contract_board(&mut state))
                } else {
                    Ok(contracts_view_text(&state))
                }
            }
            "research" => {
                if let Some(field) = args.first().copied() {
                    upgrade_research(&mut state, field)
                } else {
                    Ok(research_text(&state))
                }
            }
            "loadout" => {
                if let Some(raw) = args.first().copied() {
                    set_loadout(&mut state, raw)
                } else {
                    Ok(loadout_text(&state))
                }
            }
            "report" => {
                if args.len() == 1 && args[0] == "week" {
                    Ok(weekly_report_text(&state))
                } else if args.len() == 1 && args[0] == "faction" {
                    Ok(faction_report_text(&state))
                } else {
                    Err(anyhow::anyhow!("用法：report <week|faction>"))
                }
            }
            "missions" => {
                refill_missions(&mut state);
                Ok(missions_text(&state))
            }
            "log" => Ok(mission_log_text(&state)),
            "accept" => {
                match parse_u32_arg(args.first().copied(), "任务 id") {
                    Ok(id) => accept_mission(&mut state, id),
                    Err(error) => Err(error),
                }
            }
            "complete" => {
                match parse_u32_arg(args.first().copied(), "任务 id") {
                    Ok(id) => complete_mission(&mut state, id),
                    Err(error) => Err(error),
                }
            }
            "plan" => {
                if args.len() == 1 && args[0] == "clear" {
                    clear_plan(&mut state)
                } else if args.len() != 2 {
                    Err(anyhow::anyhow!(
                        "用法：plan <trade|patrol|salvage|training> <2h|4h|6h> 或 plan clear"
                    ))
                } else {
                    set_plan(&mut state, args[0], args[1])
                }
            }
            "shop" => Ok(shop_text()),
            "repair" => repair_ship(&mut state),
            "upgrade" => upgrade_ship(&mut state),
            "train" => train_crew(&mut state),
            "buy" => {
                match args.first().copied() {
                    Some(item) => buy_item(&mut state, item),
                    None => Err(anyhow::anyhow!("用法：buy <crew|ship|fuel|supplies>")),
                }
            }
            "challenge" => {
                if args.len() < 4 {
                    Err(anyhow::anyhow!(
                        "用法：challenge <pirate|smuggle> <1-3> <1-3> <1-3>"
                    ))
                } else {
                    let picks: Vec<String> =
                        args[1..].iter().map(|part| (*part).to_string()).collect();
                    play_challenge(&mut state, args[0], &picks)
                }
            }
            "save" => {
                save_game(save_path, &state)?;
                Ok("存档已保存。".to_string())
            }
            "exit" => {
                state.last_exit_at = Some(OffsetDateTime::now_utc().unix_timestamp());
                save_game(save_path, &state)?;
                println!("存档已保存，舰长下次见。");
                break;
            }
            _ => Err(anyhow::anyhow!(unknown_command_message(raw_command))),
        };

        match output {
            Ok(message) => println!("{message}"),
            Err(error) => println!("错误：{error}"),
        }
    }

    Ok(())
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
    let known = [
        "help", "guide", "next", "status", "missions", "crew", "talk", "recruits", "visit",
        "recruit", "contracts", "research", "report", "loadout", "log", "accept", "complete",
        "plan", "shop", "repair", "upgrade", "train", "buy", "challenge", "new", "save", "exit",
    ];
    let suggestion = known
        .iter()
        .map(|candidate| (*candidate, edit_distance(raw, candidate)))
        .min_by_key(|(_, distance)| *distance)
        .filter(|(_, distance)| *distance <= 3)
        .map(|(candidate, _)| candidate);

    match suggestion {
        Some(candidate) => format!(
            "未知命令 `{raw}`。你是不是想输入 `{candidate}`？输入 `next` 看当前推荐，或输入 `help` 查看完整命令。"
        ),
        None => format!(
            "未知命令 `{raw}`。输入 `next` 看当前推荐，或输入 `help` 查看完整命令。"
        ),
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
}
