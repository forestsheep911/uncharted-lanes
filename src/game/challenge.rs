use anyhow::{Result, anyhow, bail};
use rand::prelude::IndexedRandom;

use crate::model::{EventKind, Faction, GameState, MissionStatus};

pub(crate) fn play_challenge(
    state: &mut GameState,
    kind: &str,
    inputs: &[String],
) -> Result<String> {
    if state.missions.iter().any(|mission| {
        matches!(
            mission.status,
            MissionStatus::Accepted | MissionStatus::ReadyToTurnIn
        )
    }) {
        bail!("当前已有前台任务，请先完成或结算后再发起挑战");
    }
    if inputs.len() < 3 {
        bail!("挑战至少需要 3 个选择，示例：challenge pirate 1 2 1");
    }
    let (fuel_cost, supplies_cost) = super::challenge_resource_cost(state, kind)?;
    super::ensure_resources(state, fuel_cost, supplies_cost)?;
    super::apply_resource_delta(state, -fuel_cost, -supplies_cost);

    let mut score = state.ship.firepower
        + state.ship.engine
        + state.player.crew.len() as i32
        + super::crew_total_skill(state) / 2;
    score += super::challenge_loadout_bonus(state, kind);
    score += super::challenge_research_bonus(state, kind);
    let (title, scenes) = match kind {
        "pirate" => (
            "== 主动挑战：清剿海盗 ==".to_string(),
            super::pirate_challenge_variants(),
        ),
        "smuggle" => (
            "== 主动挑战：黑市走私 ==".to_string(),
            super::smuggle_challenge_variants(),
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
        "pirate" => resolve_pirate_challenge(state, &mut log, score, fuel_cost, supplies_cost),
        "smuggle" => resolve_smuggle_challenge(state, &mut log, score, fuel_cost, supplies_cost),
        _ => unreachable!(),
    }

    Ok(log.join("\n"))
}

fn resolve_pirate_challenge(
    state: &mut GameState,
    log: &mut Vec<String>,
    score: i32,
    fuel_cost: i32,
    supplies_cost: i32,
) {
    let reward = 145;
    if score >= 21 {
        state.player.credits += reward;
        let rep_changes = vec![
            super::adjust_reputation(state, Faction::Federation, 2),
            super::adjust_reputation(state, Faction::BlackMarket, -2),
            super::adjust_reputation(state, Faction::FringeStation, 1),
        ];
        super::push_history(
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
            super::adjust_reputation(state, Faction::Federation, 1),
            super::adjust_reputation(state, Faction::FringeStation, 1),
        ];
        super::push_history(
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
            super::adjust_reputation(state, Faction::Federation, -1),
            super::adjust_reputation(state, Faction::BlackMarket, 1),
        ];
        super::push_history(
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

fn resolve_smuggle_challenge(
    state: &mut GameState,
    log: &mut Vec<String>,
    score: i32,
    fuel_cost: i32,
    supplies_cost: i32,
) {
    let reward = 158;
    if score >= 20 {
        state.player.credits += reward;
        let rep_changes = vec![
            super::adjust_reputation(state, Faction::BlackMarket, 3),
            super::adjust_reputation(state, Faction::TradeUnion, 1),
            super::adjust_reputation(state, Faction::Federation, -1),
        ];
        super::push_history(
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
            super::adjust_reputation(state, Faction::BlackMarket, 1),
            super::adjust_reputation(state, Faction::Federation, -1),
        ];
        super::push_history(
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
            super::adjust_reputation(state, Faction::BlackMarket, -1),
            super::adjust_reputation(state, Faction::Federation, -2),
        ];
        super::push_history(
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
