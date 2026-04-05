use anyhow::{Result, bail};

use crate::model::{EventKind, GameState};

pub(crate) fn refresh_contract_board(state: &mut GameState) -> String {
    super::contracts::refresh_contracts(state);
    super::push_history(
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

pub(crate) fn upgrade_research(state: &mut GameState, field: &str) -> Result<String> {
    if !matches!(field, "propulsion" | "logistics" | "tactics") {
        bail!("研发方向只支持 propulsion / logistics / tactics");
    }
    let level = super::research_level(state, field);
    if level >= 3 {
        bail!("{}研发已达到当前上限", super::research_label(field));
    }

    let (credit_cost, supplies_cost) = super::research_upgrade_cost(level);
    if state.player.credits < credit_cost {
        bail!(
            "资金不足，{}研发需要 {} cr",
            super::research_label(field),
            credit_cost
        );
    }
    super::ensure_resources(state, 0, supplies_cost)?;

    state.player.credits -= credit_cost;
    super::apply_resource_delta(state, 0, -supplies_cost);
    match field {
        "propulsion" => state.research.propulsion += 1,
        "logistics" => state.research.logistics += 1,
        "tactics" => state.research.tactics += 1,
        _ => unreachable!(),
    }
    super::push_history(
        state,
        EventKind::Research,
        format!("完成{}研发 Lv{}", super::research_label(field), level + 1),
        -credit_cost,
        0,
        0,
        -supplies_cost,
        vec![],
    );

    Ok(format!(
        "{}研发已提升至 Lv{}。",
        super::research_label(field),
        super::research_level(state, field)
    ))
}
