use anyhow::{Result, bail};

use crate::model::{CrewDiscipline, CrewMember, CrewRarity, CrewStation, EventKind, GameState};

pub(crate) fn repair_ship(state: &mut GameState) -> Result<String> {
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
    super::push_history(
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

pub(crate) fn upgrade_ship(state: &mut GameState) -> Result<String> {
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
    super::refresh_available_missions(state);
    super::push_history(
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
        super::mission_board_tier(state)
    ))
}

pub(crate) fn train_crew(state: &mut GameState) -> Result<String> {
    if state.player.credits < 60 {
        bail!("资金不足，训练需要 60 cr");
    }
    super::ensure_resources(state, 0, 1)?;

    state.player.credits -= 60;
    super::apply_resource_delta(state, 0, -1);
    super::apply_training(state, 2);
    super::push_history(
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
        super::crew_total_skill(state)
    ))
}

pub(crate) fn buy_item(state: &mut GameState, item: &str) -> Result<String> {
    match item {
        "crew" => {
            if state.player.credits < 90 {
                bail!("资金不足，招募船员需要 90 cr");
            }
            state.player.credits -= 90;
            state.player.crew.push(CrewMember {
                name: format!("Crew-{}", state.player.crew.len() + 1),
                epithet: "补员".to_string(),
                role: "通用船员".to_string(),
                skill: 1,
                rarity: CrewRarity::Common,
                discipline: CrewDiscipline::Generalist,
                preferred_station: CrewStation::Flexible,
                trait_summary: "能补齐基础岗位，但没有鲜明专精。".to_string(),
                build_focus: "过渡编制、低成本补槽".to_string(),
                counters: "无明显克制".to_string(),
                countered_by: "高强度专精对局".to_string(),
                weekly_pay: 5,
                skill_ceiling: 4,
            });
            super::push_history(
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
            state.ship.crew_capacity = 10;
            state.ship.active_crew_slots = 6;
            if state.ship.default_sortie_crew.len() > state.ship.active_crew_slots {
                state
                    .ship
                    .default_sortie_crew
                    .truncate(state.ship.active_crew_slots);
            }
            state.ship.firepower = 12;
            state.ship.engine = 10;
            state.ship.upgrade_tier = state.ship.upgrade_tier.max(2);
            super::refresh_available_missions(state);
            super::push_history(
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
                super::mission_board_tier(state)
            ))
        }
        "fuel" => {
            if state.player.credits < 30 {
                bail!("资金不足，补充燃料需要 30 cr");
            }
            state.player.credits -= 30;
            super::apply_resource_delta(state, 6, 0);
            super::push_history(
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
            super::apply_resource_delta(state, 0, 5);
            super::push_history(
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
