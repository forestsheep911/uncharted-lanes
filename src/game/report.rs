use std::collections::BTreeMap;

use crate::model::{EventKind, Faction, GameState};

pub fn weekly_report_text(state: &GameState) -> String {
    let now = time::OffsetDateTime::now_utc().unix_timestamp();
    let since = now - 7 * 24 * 3600;
    let recent: Vec<_> = state
        .history
        .iter()
        .filter(|event| event.timestamp >= since)
        .collect();

    if recent.is_empty() {
        return "== 周报 ==\n最近 7 天还没有记录到可分析的历史事件。".to_string();
    }

    let income: i32 = recent
        .iter()
        .filter(|event| event.credits_delta > 0)
        .map(|event| event.credits_delta)
        .sum();
    let expense: i32 = recent
        .iter()
        .filter(|event| event.credits_delta < 0)
        .map(|event| -event.credits_delta)
        .sum();
    let hull_loss: i32 = recent
        .iter()
        .filter(|event| event.hull_delta < 0)
        .map(|event| -event.hull_delta)
        .sum();
    let fuel_used: i32 = recent
        .iter()
        .filter(|event| event.fuel_delta < 0)
        .map(|event| -event.fuel_delta)
        .sum();
    let supplies_used: i32 = recent
        .iter()
        .filter(|event| event.supplies_delta < 0)
        .map(|event| -event.supplies_delta)
        .sum();

    let mut breakdown = BTreeMap::<&'static str, i32>::new();
    let mut rep_changes = BTreeMap::<&'static str, i32>::new();
    for event in &recent {
        let key = event_kind_label(&event.kind);
        *breakdown.entry(key).or_default() += event.credits_delta;
        for change in &event.reputation_changes {
            *rep_changes.entry(change.faction.label()).or_default() += change.delta;
        }
    }

    let mut lines = vec![
        "== 周报 ==".to_string(),
        format!("最近 7 天记录事件：{}", recent.len()),
        format!("总收入：{} cr", income),
        format!("总支出：{} cr", expense),
        format!("净收益：{} cr", income - expense),
        format!("累计船体损伤：{}", hull_loss),
        format!("累计燃料消耗：{}", fuel_used),
        format!("累计补给消耗：{}", supplies_used),
        "收入来源：".to_string(),
    ];

    for (label, value) in breakdown.iter().filter(|(_, value)| **value != 0) {
        lines.push(format!("  {}: {} cr", label, value));
    }

    lines.push("声望变化：".to_string());
    for (label, delta) in rep_changes.iter().filter(|(_, delta)| **delta != 0) {
        let prefix = if *delta > 0 { "+" } else { "" };
        lines.push(format!("  {}: {}{}", label, prefix, delta));
    }

    if let Some(last) = recent.last() {
        lines.push(format!("最近一条记录：{}", last.summary));
    }
    if let Some(faction) = major_employer_label(&rep_changes) {
        lines.push(format!("最近主要为{}做事。", faction));
    }

    lines.join("\n")
}

pub fn faction_report_text(state: &GameState) -> String {
    let now = time::OffsetDateTime::now_utc().unix_timestamp();
    let since = now - 7 * 24 * 3600;
    let mut lines = vec!["== 势力简报 ==".to_string()];

    for faction in [
        Faction::Federation,
        Faction::TradeUnion,
        Faction::FringeStation,
        Faction::BlackMarket,
    ] {
        let reputation = state
            .reputations
            .iter()
            .find(|rep| rep.faction == faction)
            .map(|rep| rep.value)
            .unwrap_or_default();
        let weekly_delta: i32 = state
            .history
            .iter()
            .filter(|event| event.timestamp >= since)
            .flat_map(|event| event.reputation_changes.iter())
            .filter(|change| change.faction == faction)
            .map(|change| change.delta)
            .sum();
        let contract = state
            .contracts
            .iter()
            .find(|contract| contract.faction == faction);
        let contract_text = match contract {
            Some(contract) => format!(
                "当前委托：{}，额外 {} cr / +{} 声望",
                contract.preferred_kind.label(),
                contract.bonus_credits,
                contract.bonus_reputation
            ),
            None => "当前委托：无".to_string(),
        };
        let weekly_prefix = if weekly_delta > 0 { "+" } else { "" };
        lines.push(format!(
            "{} | 当前声望 {} | 最近 7 天 {}{} | {}",
            faction.label(),
            reputation,
            weekly_prefix,
            weekly_delta,
            contract_text
        ));
    }

    lines.join("\n")
}

fn major_employer_label(rep_changes: &BTreeMap<&'static str, i32>) -> Option<&'static str> {
    rep_changes
        .iter()
        .filter(|(_, delta)| **delta > 0)
        .max_by_key(|(_, delta)| **delta)
        .map(|(label, _)| *label)
}

fn event_kind_label(kind: &EventKind) -> &'static str {
    match kind {
        EventKind::MissionCompleted => "任务完成",
        EventKind::MissionFailed => "任务失败",
        EventKind::OfflinePlan => "离线计划",
        EventKind::ChallengePirate => "清剿海盗",
        EventKind::ChallengeSmuggle => "黑市走私",
        EventKind::Repair => "维修",
        EventKind::Upgrade => "升级",
        EventKind::BuyCrew => "招募船员",
        EventKind::RecruitSpecialist => "招募人才",
        EventKind::BuyShip => "购入飞船",
        EventKind::BuyFuel => "购入燃料",
        EventKind::BuySupplies => "购入补给",
        EventKind::Train => "训练",
        EventKind::Research => "研发",
        EventKind::ContractRefresh => "委托刷新",
        EventKind::NewGame => "新游戏",
    }
}
