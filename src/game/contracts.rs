use rand::prelude::IndexedRandom;

use crate::model::{Faction, FactionContract, GameState, Mission, MissionKind};

pub fn ensure_contracts(state: &mut GameState) {
    if state.contracts.is_empty() {
        refresh_contracts(state);
    }
}

pub fn contracts_text(state: &GameState) -> String {
    let mut lines = vec!["== 势力委托 ==".to_string()];
    for contract in &state.contracts {
        lines.push(format!(
            "{}：偏好 {} | 额外奖金 {} cr | 额外声望 +{} | {}",
            contract.faction.label(),
            contract.preferred_kind.label(),
            contract.bonus_credits,
            contract.bonus_reputation,
            contract.note
        ));
    }
    lines.push("输入 `contracts refresh` 刷新一轮委托偏好。".to_string());
    lines.join("\n")
}

pub fn contracts_brief_lines(state: &GameState) -> Vec<String> {
    let mut lines = vec!["当前委托：".to_string()];
    for contract in &state.contracts {
        lines.push(format!(
            "  {} -> {} (+{} cr / +{} 声望)",
            contract.faction.label(),
            contract.preferred_kind.label(),
            contract.bonus_credits,
            contract.bonus_reputation
        ));
    }
    lines
}

pub fn refresh_contracts(state: &mut GameState) {
    state.contracts = [
        Faction::Federation,
        Faction::TradeUnion,
        Faction::FringeStation,
        Faction::BlackMarket,
    ]
    .into_iter()
    .map(generate_contract)
    .collect();
}

pub fn contract_bonus_for_mission<'a>(
    state: &'a GameState,
    mission: &Mission,
) -> Option<&'a FactionContract> {
    state
        .contracts
        .iter()
        .find(|contract| contract.faction == mission.faction && contract.preferred_kind == mission.kind)
}

fn generate_contract(faction: Faction) -> FactionContract {
    let mut rng = rand::rng();
    let variants = match faction {
        Faction::Federation => &[
            (
                MissionKind::Patrol,
                26,
                1,
                "联邦需要稳定边境秩序，偏好执行巡逻与护航风格的委托。",
            ),
            (
                MissionKind::PirateHunt,
                34,
                2,
                "联邦正在追加剿匪预算，清剿海盗会得到额外结算。",
            ),
        ][..],
        Faction::TradeUnion => &[
            (
                MissionKind::Transport,
                24,
                1,
                "商盟急着疏通货流，运输任务会给更高回扣。",
            ),
            (
                MissionKind::Procurement,
                20,
                1,
                "商盟在补库存，采买交付类工作更受欢迎。",
            ),
        ][..],
        Faction::FringeStation => &[
            (
                MissionKind::Procurement,
                28,
                2,
                "边境站缺关键零件，采买类任务的优先级很高。",
            ),
            (
                MissionKind::Transport,
                18,
                1,
                "边境站正在补民生物资，短途运输任务容易拿到好评。",
            ),
        ][..],
        Faction::BlackMarket => &[
            (
                MissionKind::Transport,
                30,
                1,
                "黑市在找靠得住的暗线运输人，运输单的抽成更高。",
            ),
            (
                MissionKind::PirateHunt,
                22,
                1,
                "黑市也会借刀杀人，替他们清掉不听话的海盗同样有赏。",
            ),
        ][..],
    };

    let (preferred_kind, bonus_credits, bonus_reputation, note) =
        variants.choose(&mut rng).expect("contract variants");

    FactionContract {
        faction,
        preferred_kind: *preferred_kind,
        bonus_credits: *bonus_credits,
        bonus_reputation: *bonus_reputation,
        note: (*note).to_string(),
    }
}
