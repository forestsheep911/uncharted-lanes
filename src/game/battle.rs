use anyhow::{Result, anyhow, bail};

use crate::model::{
    BattleAction, BattleKind, BattleOfficerState, BattleShipState, BattleState, BattleTactic,
    BattleUnit, DefenseProfile, EnemyIntent, EventKind, Faction, GameState, Loadout, ShipSizeClass,
    WeaponType,
};

const BATTLE_TICK_MS: i64 = 250;
const MAX_BATTLE_TICKS_PER_FRAME: usize = 8;

#[derive(Debug, Clone, Copy, Default)]
struct SortieSynergy {
    match_count: i32,
    coordination: i32,
    offense: i32,
    defense: i32,
    control: i32,
}

pub(crate) fn combat_text(state: &GameState) -> String {
    if let Some(battle) = &state.active_battle {
        return battle_text(battle);
    }

    let flagship = flagship_battle_unit(state);
    let enemy = sample_enemy_for_tier(state);
    let hit = estimated_hit_chance(&flagship, &enemy);
    let pressure = expected_pressure(&flagship, &enemy);

    [
        "== 战斗面板 ==",
        &format_battle_setup_summary(state),
        "",
        "旗舰",
        &format_battle_unit(&flagship),
        "",
        "样板敌舰",
        &format_battle_unit(&enemy),
        "",
        "对位预估",
        &format!(
            "命中把握：{}% | 交火压力：{} | 武器关系：{}",
            hit,
            pressure,
            weapon_soft_counter_note(flagship.weapon_type, &enemy)
        ),
        &format!(
            "敌方回击：{}% | 敌方武器关系：{}",
            estimated_hit_chance(&enemy, &flagship),
            weapon_soft_counter_note(enemy.weapon_type, &flagship)
        ),
        "",
        "fit weapon <laser|kinetic|missile|ion>",
        "fit defense <balanced|shield|armor|ecm>",
        "fit tactic <aggressive|balanced|defensive|disruptive>",
        "fit retreat <0|20|35|50>",
        "assign <gunnery|engineering|ewar> <名字|clear>",
    ]
    .join("\n")
}

pub(crate) fn fit_text(state: &GameState) -> String {
    [
        "== 战斗配置 ==",
        &format_battle_setup_summary(state),
        "",
        "岗位说明：",
        "gunnery      火控官，决定命中和火力兑现",
        "engineering  工程官，决定护盾抢修和生存韧性",
        "ewar         电子战官，决定传感、干扰和规避",
        "",
        "输入 `combat` 看这套配置在战斗里的预估表现。",
    ]
    .join("\n")
}

pub(crate) fn set_battle_fit(state: &mut GameState, field: &str, value: &str) -> Result<String> {
    if state.active_battle.is_some() {
        bail!("战斗中不能修改战斗配置");
    }

    match field {
        "weapon" => {
            let weapon = parse_weapon_type(value)?;
            state.ship.combat.weapon_type = weapon;
            Ok(format!("主武器已切换为：{}。", weapon.label()))
        }
        "defense" => {
            let defense = parse_defense_profile(value)?;
            state.ship.combat.defense_profile = defense;
            Ok(format!("防御倾向已切换为：{}。", defense.label()))
        }
        "tactic" => {
            let tactic = parse_tactic(value)?;
            state.ship.combat.tactic = tactic;
            Ok(format!("战术姿态已切换为：{}。", tactic.label()))
        }
        "retreat" => {
            let threshold = value
                .parse::<i32>()
                .map_err(|_| anyhow!("撤退阈值必须是数字"))?;
            if ![0, 20, 35, 50].contains(&threshold) {
                bail!("撤退阈值只支持 0 / 20 / 35 / 50");
            }
            state.ship.combat.retreat_threshold = threshold;
            Ok(format!("自动撤退阈值已设置为 Hull <= {}%。", threshold))
        }
        _ => bail!("fit 只支持 weapon / defense / tactic / retreat"),
    }
}

pub(crate) fn assign_battle_crew(
    state: &mut GameState,
    slot: &str,
    target: &str,
) -> Result<String> {
    if state.active_battle.is_some() {
        bail!("战斗中不能重新分配岗位");
    }

    let slot_label = assignment_slot_label(slot)?;
    let assignment = match slot {
        "gunnery" | "fire_control" => &mut state.ship.combat.crew_assignments.gunnery,
        "engineering" | "engineer" => &mut state.ship.combat.crew_assignments.engineering,
        "ewar" | "electronic" => &mut state.ship.combat.crew_assignments.ewar,
        _ => bail!("岗位只支持 gunnery / engineering / ewar"),
    };

    if target.eq_ignore_ascii_case("clear") {
        *assignment = None;
        return Ok(format!("已清空 {slot_label}。"));
    }

    let member = state
        .player
        .crew
        .iter()
        .find(|member| member.name.eq_ignore_ascii_case(target))
        .ok_or_else(|| anyhow!("找不到船员 `{target}`，输入 `crew` 查看名单"))?;

    *assignment = Some(member.name.clone());
    Ok(format!(
        "{} 已被指定为 {}。{}",
        member.name,
        slot_label,
        assignment_flavor(slot_label, member.role.as_str())
    ))
}

pub(crate) fn battle_text(battle: &BattleState) -> String {
    [
        "== 战斗进行中 ==",
        &format!(
            "{} | 时间片 {} | 敌方态势：{}",
            battle.kind.label(),
            battle.turn,
            battle.enemy_intent.label()
        ),
        "",
        "我方旗舰",
        &format_runtime_ship(&battle.player),
        &format_effects_line("我方状态", &battle.player),
        "",
        "敌方目标",
        &format_runtime_ship(&battle.enemy),
        &format_effects_line("敌方状态", &battle.enemy),
        "",
        "战斗正在自动演算。战中只保留 `retreat` 作为手动止损。",
    ]
    .join("\n")
}

pub(crate) fn start_pirate_battle(state: &mut GameState) -> Result<String> {
    start_pirate_battle_with_mode(state, true, true)
}

pub(crate) fn start_dev_battle(state: &mut GameState) -> Result<String> {
    start_pirate_battle_with_mode(state, false, false)
}

pub(crate) fn clear_dev_battle(state: &mut GameState) -> Result<String> {
    if state.active_battle.take().is_some() {
        Ok("已强制清除当前战斗状态。".to_string())
    } else {
        bail!("当前没有进行中的战斗")
    }
}

pub(crate) fn advance_battle_realtime(state: &mut GameState) -> Vec<String> {
    let Some(snapshot) = state.active_battle.as_ref() else {
        return Vec::new();
    };
    let now_ms = real_now_ms();
    if now_ms - snapshot.last_tick_ms < BATTLE_TICK_MS {
        return Vec::new();
    }

    let mut lines = Vec::new();
    let mut ticks = 0usize;
    while ticks < MAX_BATTLE_TICKS_PER_FRAME {
        let Some(last_tick_ms) = state
            .active_battle
            .as_ref()
            .map(|battle| battle.last_tick_ms)
        else {
            break;
        };
        if now_ms - last_tick_ms < BATTLE_TICK_MS {
            break;
        }
        lines.extend(process_battle_tick(state));
        ticks += 1;
        if state.active_battle.is_none() {
            break;
        }
    }
    lines
}

fn start_pirate_battle_with_mode(
    state: &mut GameState,
    check_frontline_busy: bool,
    charge_cost: bool,
) -> Result<String> {
    if state.active_battle.is_some() {
        bail!("你已经处于战斗中");
    }
    if check_frontline_busy
        && state.missions.iter().any(|mission| {
            matches!(
                mission.status,
                crate::model::MissionStatus::Accepted | crate::model::MissionStatus::ReadyToTurnIn
            )
        })
    {
        bail!("当前已有前台任务，请先等这单结束后再发起战斗");
    }

    if charge_cost {
        let (fuel_cost, supplies_cost) = super::challenge_resource_cost(state, "pirate")?;
        super::ensure_resources(state, fuel_cost, supplies_cost)?;
        super::apply_resource_delta(state, -fuel_cost, -supplies_cost);
    }

    let player = battle_ship_state_from_unit(state, flagship_battle_unit(state));
    let enemy = battle_ship_state_from_unit(state, sample_enemy_for_tier(state));
    let enemy_intent = choose_enemy_intent(1, &enemy);
    state.active_battle = Some(BattleState {
        kind: BattleKind::PirateSkirmish,
        turn: 1,
        player,
        enemy,
        enemy_intent,
        last_tick_ms: real_now_ms(),
        gunnery_officer: assigned_officer(
            state,
            state.ship.combat.crew_assignments.gunnery.as_deref(),
        ),
        engineering_officer: assigned_officer(
            state,
            state.ship.combat.crew_assignments.engineering.as_deref(),
        ),
        ewar_officer: assigned_officer(state, state.ship.combat.crew_assignments.ewar.as_deref()),
        gunnery_cooldown_ticks: 0,
        engineering_cooldown_ticks: 0,
        ewar_cooldown_ticks: 0,
        last_player_action: None,
    });

    Ok([
        if charge_cost {
            "警报：已进入海盗遭遇战。"
        } else {
            "开发模式：已直接注入海盗遭遇战。"
        },
        "战斗已进入短时间片自动演算模式。",
        &battle_text(state.active_battle.as_ref().expect("battle just created")),
        "战中不再接收普通指令，只保留 `retreat` 作为止损。",
    ]
    .join("\n"))
}

pub(crate) fn resolve_battle_command(state: &mut GameState, raw: &str) -> Result<String> {
    match raw {
        "retreat" => retreat_from_battle(state),
        _ => bail!("战斗正在自动进行。战中只允许输入 `retreat`。"),
    }
}

pub(crate) fn flagship_battle_unit(state: &GameState) -> BattleUnit {
    let loadout = state.ship.loadout;
    let size = state.ship.combat.size_class;
    let crew_bonus = (super::crew_total_skill(state) / 3).max(0);
    let cargo_drag = (state.ship.cargo_capacity / 8).max(0);
    let tier_bonus = state.ship.upgrade_tier as i32;
    let synergy = sortie_synergy(state);
    let gunnery =
        assigned_skill_bonus(state, state.ship.combat.crew_assignments.gunnery.as_deref());
    let engineering = assigned_skill_bonus(
        state,
        state.ship.combat.crew_assignments.engineering.as_deref(),
    );
    let ewar = assigned_skill_bonus(state, state.ship.combat.crew_assignments.ewar.as_deref());

    let size_hull = match size {
        ShipSizeClass::Light => -8,
        ShipSizeClass::Medium => 0,
        ShipSizeClass::Heavy => 16,
    };
    let size_armor = match size {
        ShipSizeClass::Light => -1,
        ShipSizeClass::Medium => 0,
        ShipSizeClass::Heavy => 4,
    };
    let size_maneuver = match size {
        ShipSizeClass::Light => 3,
        ShipSizeClass::Medium => 0,
        ShipSizeClass::Heavy => -3,
    };

    let (
        loadout_hull,
        loadout_shield,
        loadout_maneuver,
        loadout_accuracy,
        loadout_power,
        loadout_cargo,
    ) = match loadout {
        Loadout::Balanced => (0, 0, 0, 0, 0, 0),
        Loadout::Combat => (0, 3, 2, 2, 3, -4),
        Loadout::Cargo => (4, -2, -2, -1, -2, 8),
    };
    let (defense_shield, defense_armor, defense_ecm, defense_maneuver) =
        match state.ship.combat.defense_profile {
            DefenseProfile::Balanced => (0, 0, 0, 0),
            DefenseProfile::Shield => (4, -1, 0, -1),
            DefenseProfile::Armor => (0, 3, 0, -1),
            DefenseProfile::Ecm => (-1, -1, 3, 2),
        };
    let (tactic_power, tactic_accuracy, tactic_shield, tactic_sensor) =
        match state.ship.combat.tactic {
            BattleTactic::Aggressive => (2, 1, -1, 0),
            BattleTactic::Balanced => (0, 0, 0, 0),
            BattleTactic::Defensive => (-1, 0, 3, 0),
            BattleTactic::Disruptive => (-1, 1, 0, 2),
        };

    BattleUnit {
        name: state.ship.name.clone(),
        role: format!(
            "{} | 火控 {} / 工程 {} / 电战 {}",
            state.ship.combat.tactic.label(),
            assignment_name(state.ship.combat.crew_assignments.gunnery.as_deref()),
            assignment_name(state.ship.combat.crew_assignments.engineering.as_deref()),
            assignment_name(state.ship.combat.crew_assignments.ewar.as_deref())
        ),
        size_class: size,
        hull: (state.ship.max_hull + size_hull + loadout_hull + tier_bonus * 4).max(40),
        shield: (state.ship.combat.shield
            + i32::from(state.research.tactics)
            + loadout_shield
            + defense_shield
            + engineering / 2
            + tactic_shield
            + synergy.defense.min(3))
        .max(0),
        armor: (state.ship.combat.armor + size_armor + tier_bonus + defense_armor).max(0),
        maneuver: (state.ship.combat.maneuver
            + size_maneuver
            + (state.ship.engine / 2)
            + loadout_maneuver
            + defense_maneuver
            + ewar / 3
            + synergy.coordination.min(2)
            - cargo_drag)
            .max(1),
        accuracy: (state.ship.combat.accuracy
            + (state.ship.firepower / 3)
            + crew_bonus
            + loadout_accuracy
            + gunnery
            + tactic_accuracy
            + synergy.coordination)
            .max(1),
        sensor: (state.ship.combat.sensor
            + i32::from(state.research.tactics)
            + crew_bonus / 2
            + ewar
            + tactic_sensor
            + synergy.control.min(3))
        .max(1),
        ecm: (state.ship.combat.ecm
            + (state.ship.engine / 3)
            + defense_ecm
            + ewar
            + synergy.control / 2)
            .max(0),
        weapon_power: (state.ship.firepower
            + tier_bonus * 2
            + loadout_power
            + gunnery
            + tactic_power
            + synergy.offense.min(3))
        .max(1),
        weapon_type: state.ship.combat.weapon_type,
        cargo_capacity: (state.ship.cargo_capacity + loadout_cargo).max(4),
    }
}

pub(crate) fn sample_enemy_for_tier(state: &GameState) -> BattleUnit {
    match super::mission_board_tier(state) {
        1 => BattleUnit {
            name: "碎石带海盗快艇".to_string(),
            role: "骚扰截击".to_string(),
            size_class: ShipSizeClass::Light,
            hull: 72,
            shield: 6,
            armor: 4,
            maneuver: 11,
            accuracy: 9,
            sensor: 6,
            ecm: 6,
            weapon_power: 8,
            weapon_type: WeaponType::Missile,
            cargo_capacity: 4,
        },
        2 => BattleUnit {
            name: "边境掠袭炮艇".to_string(),
            role: "正面炮击".to_string(),
            size_class: ShipSizeClass::Medium,
            hull: 94,
            shield: 9,
            armor: 9,
            maneuver: 8,
            accuracy: 10,
            sensor: 7,
            ecm: 5,
            weapon_power: 11,
            weapon_type: WeaponType::Kinetic,
            cargo_capacity: 8,
        },
        _ => BattleUnit {
            name: "海盗据点镇守舰".to_string(),
            role: "重型压制".to_string(),
            size_class: ShipSizeClass::Heavy,
            hull: 128,
            shield: 12,
            armor: 14,
            maneuver: 5,
            accuracy: 11,
            sensor: 8,
            ecm: 6,
            weapon_power: 14,
            weapon_type: WeaponType::Laser,
            cargo_capacity: 12,
        },
    }
}

pub(crate) fn estimated_hit_chance(attacker: &BattleUnit, defender: &BattleUnit) -> i32 {
    let base = 58 + attacker.accuracy + attacker.sensor / 2;
    let defense = defender.maneuver + defender.ecm / 2;
    (base - defense).clamp(25, 90)
}

pub(crate) fn expected_pressure(attacker: &BattleUnit, defender: &BattleUnit) -> &'static str {
    let hit = estimated_hit_chance(attacker, defender);
    let pressure =
        attacker.weapon_power + weapon_modifier(attacker.weapon_type, defender) + hit / 10
            - (defender.shield + defender.armor) / 4;

    match pressure {
        i if i <= 7 => "偏低",
        8..=11 => "均衡",
        _ => "偏强",
    }
}

pub(crate) fn weapon_modifier(weapon_type: WeaponType, defender: &BattleUnit) -> i32 {
    match weapon_type {
        WeaponType::Laser => {
            if defender.shield >= defender.armor {
                3
            } else {
                0
            }
        }
        WeaponType::Kinetic => {
            if defender.armor >= defender.shield {
                3
            } else {
                1
            }
        }
        WeaponType::Missile => {
            if defender.maneuver >= 10 || defender.ecm >= 7 {
                -1
            } else {
                2
            }
        }
        WeaponType::Ion => {
            if defender.shield >= 8 || defender.sensor >= 8 {
                2
            } else {
                0
            }
        }
    }
}

pub(crate) fn weapon_soft_counter_note(weapon_type: WeaponType, defender: &BattleUnit) -> String {
    match weapon_type {
        WeaponType::Laser if defender.shield >= defender.armor => {
            "激光压盾更舒服，对方护盾偏厚".to_string()
        }
        WeaponType::Kinetic if defender.armor >= defender.shield => {
            "动能更擅长打甲，对方装甲吃亏".to_string()
        }
        WeaponType::Missile if defender.maneuver >= 10 || defender.ecm >= 7 => {
            "导弹容易被规避或干扰，对方比较克制".to_string()
        }
        WeaponType::Ion if defender.sensor >= 8 || defender.shield >= 8 => {
            "离子更适合压系统和护盾，这一轮有发挥空间".to_string()
        }
        WeaponType::Laser => "激光稳定削盾，但打重甲不算突出".to_string(),
        WeaponType::Kinetic => "动能正面压制稳定，但命中压力更吃机动差".to_string(),
        WeaponType::Missile => "导弹爆发高，但怕高机动和电子干扰".to_string(),
        WeaponType::Ion => "离子适合拆系统，纯杀伤不是强项".to_string(),
    }
}

fn retreat_from_battle(state: &mut GameState) -> Result<String> {
    let battle = state
        .active_battle
        .take()
        .ok_or_else(|| anyhow!("当前没有进行中的战斗"))?;
    let hull_loss = 4;
    state.ship.hull = (battle.player.hull - hull_loss).max(1);
    super::push_history(
        state,
        EventKind::ChallengePirate,
        "海盗遭遇战：主动撤退".to_string(),
        0,
        -hull_loss,
        0,
        0,
        vec![],
    );
    Ok(format!(
        "撤退成功，旗舰脱离战场，船体额外 -{hull_loss}。这次没有奖励，但代价较轻。"
    ))
}

fn process_battle_tick(state: &mut GameState) -> Vec<String> {
    let Some(mut battle) = state.active_battle.take() else {
        return Vec::new();
    };
    battle.last_tick_ms += BATTLE_TICK_MS;
    battle.turn += 1;

    let mut lines = Vec::new();
    decay_effects(&mut battle.player);
    decay_effects(&mut battle.enemy);
    apply_regeneration_tick(&mut battle.player, &battle.engineering_officer, &mut lines);
    reduce_cooldowns(&mut battle);
    trigger_player_skills(&mut battle, &mut lines);

    if battle.turn % 8 == 0 {
        battle.enemy_intent = choose_enemy_intent(battle.turn, &battle.enemy);
    }

    if ship_fires_this_tick(&mut battle.player) {
        let hit = runtime_hit_chance(&battle.player, &battle.enemy, None);
        let damage = runtime_damage(&battle.player, &battle.enemy, hit, None, None);
        let (shield_loss, hull_loss) = apply_damage(&battle.player, &mut battle.enemy, damage);
        lines.push(format!(
            "{} 持续开火，命中 {}%，造成 Shield -{} / Hull -{}。",
            battle.player.name, hit, shield_loss, hull_loss
        ));
    }

    if battle.enemy.hull <= 0 {
        return vec![finish_battle_victory(state, battle, lines)];
    }

    if ship_fires_this_tick(&mut battle.enemy) {
        let hit = runtime_hit_chance(&battle.enemy, &battle.player, Some(battle.enemy_intent));
        let damage = runtime_damage(
            &battle.enemy,
            &battle.player,
            hit,
            None,
            Some(battle.enemy_intent),
        );
        let (shield_loss, hull_loss) = apply_damage(&battle.enemy, &mut battle.player, damage);
        lines.push(format!(
            "{} 持续压制，命中 {}%，造成 Shield -{} / Hull -{}。",
            battle.enemy.name, hit, shield_loss, hull_loss
        ));
    }

    if should_auto_retreat(&battle.player) {
        let hull_loss = 3;
        state.ship.hull = (battle.player.hull - hull_loss).max(1);
        super::push_history(
            state,
            EventKind::ChallengePirate,
            "海盗遭遇战：自动撤退".to_string(),
            0,
            -hull_loss,
            0,
            0,
            vec![],
        );
        return vec![format!(
            "{} 判定局势过险，按撤退阈值自动跳脱，船体额外 -{hull_loss}。",
            battle.player.name
        )];
    }
    if battle.player.hull <= 0 {
        return vec![finish_battle_defeat(state, battle, lines)];
    }

    sync_ship_from_battle(state, &battle);
    state.active_battle = Some(battle);
    lines
}

fn decay_effects(ship: &mut BattleShipState) {
    ship.accuracy_buff_ticks = ship.accuracy_buff_ticks.saturating_sub(1);
    ship.damage_buff_ticks = ship.damage_buff_ticks.saturating_sub(1);
    ship.repair_ticks = ship.repair_ticks.saturating_sub(1);
    ship.laser_immunity_ticks = ship.laser_immunity_ticks.saturating_sub(1);
    ship.accuracy_debuff_ticks = ship.accuracy_debuff_ticks.saturating_sub(1);
}

fn reduce_cooldowns(battle: &mut BattleState) {
    battle.gunnery_cooldown_ticks = battle.gunnery_cooldown_ticks.saturating_sub(1);
    battle.engineering_cooldown_ticks = battle.engineering_cooldown_ticks.saturating_sub(1);
    battle.ewar_cooldown_ticks = battle.ewar_cooldown_ticks.saturating_sub(1);
}

fn apply_regeneration_tick(
    player: &mut BattleShipState,
    engineering_officer: &BattleOfficerState,
    lines: &mut Vec<String>,
) {
    if player.repair_ticks == 0 {
        return;
    }
    let shield_gain = ((1 + engineering_officer.skill / 4).max(1)
        + engineering_shield_bonus(engineering_officer.name.as_deref()))
    .max(1);
    let hull_gain = engineering_hull_gain(player.repair_ticks, engineering_officer.name.as_deref());
    let before_shield = player.shield;
    let before_hull = player.hull;
    player.shield = (player.shield + shield_gain).min(player.max_shield);
    player.hull = (player.hull + hull_gain).min(player.max_hull);
    let actual_shield = player.shield - before_shield;
    let actual_hull = player.hull - before_hull;
    if actual_shield > 0 || actual_hull > 0 {
        let engineer = engineering_officer.name.as_deref().unwrap_or("工程组");
        let skill_name = engineering_skill_name(engineering_officer.name.as_deref());
        lines.push(format!(
            "{engineer} 的「{skill_name}」持续生效，护盾 +{actual_shield}，船体 +{actual_hull}。"
        ));
    }
}

fn trigger_player_skills(battle: &mut BattleState, lines: &mut Vec<String>) {
    if battle.gunnery_officer.skill > 0
        && battle.gunnery_cooldown_ticks == 0
        && (battle.enemy.shield * 2 <= battle.enemy.max_shield
            || battle.player.damage_buff_ticks == 0)
    {
        let gunnery_name = battle.gunnery_officer.name.clone();
        battle.player.accuracy_buff_ticks = gunnery_accuracy_ticks(gunnery_name.as_deref());
        battle.player.damage_buff_ticks = gunnery_damage_ticks(gunnery_name.as_deref());
        battle.gunnery_cooldown_ticks = gunnery_cooldown_ticks(gunnery_name.as_deref());
        apply_gunnery_signature(battle, lines);
        let name = battle.gunnery_officer.name.as_deref().unwrap_or("火控官");
        let skill_name = gunnery_skill_name(gunnery_name.as_deref());
        lines.push(format!(
            "{name} 发动「{skill_name}」，接下来数秒火力与命中显著提升。"
        ));
    }

    if battle.engineering_officer.skill > 0
        && battle.engineering_cooldown_ticks == 0
        && (battle.player.hull * 100 <= battle.player.max_hull * 75
            || battle.player.shield * 100 <= battle.player.max_shield * 50)
    {
        let engineering_name = battle.engineering_officer.name.clone();
        battle.player.repair_ticks = engineering_repair_ticks(engineering_name.as_deref());
        battle.engineering_cooldown_ticks = engineering_cooldown_ticks(engineering_name.as_deref());
        apply_engineering_signature(battle, lines);
        let name = battle
            .engineering_officer
            .name
            .as_deref()
            .unwrap_or("工程官");
        let skill_name = engineering_skill_name(engineering_name.as_deref());
        lines.push(format!(
            "{name} 启动「{skill_name}」，持续恢复护盾并稳住船体。"
        ));
    }

    if battle.ewar_officer.skill > 0 && battle.ewar_cooldown_ticks == 0 {
        let ewar_name = battle.ewar_officer.name.clone();
        let name = ewar_name.as_deref().unwrap_or("电子战官");
        if battle.enemy.weapon_type == WeaponType::Laser && battle.player.laser_immunity_ticks == 0
        {
            battle.player.laser_immunity_ticks = ewar_defense_ticks(ewar_name.as_deref());
            battle.ewar_cooldown_ticks = ewar_cooldown_ticks(ewar_name.as_deref(), true);
            apply_ewar_defense_signature(battle, lines);
            let skill_name = ewar_defense_skill_name(ewar_name.as_deref());
            lines.push(format!(
                "{name} 展开「{skill_name}」，短时间内几乎免疫激光打击。"
            ));
        } else if battle.enemy.accuracy_debuff_ticks == 0 {
            battle.enemy.accuracy_debuff_ticks = ewar_disrupt_ticks(ewar_name.as_deref());
            battle.ewar_cooldown_ticks = ewar_cooldown_ticks(ewar_name.as_deref(), false);
            apply_ewar_disrupt_signature(battle, lines);
            let skill_name = ewar_disrupt_skill_name(ewar_name.as_deref());
            lines.push(format!(
                "{name} 释放「{skill_name}」，敌舰命中在数秒内下降。"
            ));
        }
    }
}

fn apply_gunnery_signature(battle: &mut BattleState, lines: &mut Vec<String>) {
    match battle.gunnery_officer.name.as_deref() {
        Some("Qin") => {
            let strike = 3 + battle.gunnery_officer.skill / 2;
            let (shield_loss, hull_loss) = apply_signature_strike(&mut battle.enemy, strike, true);
            lines.push(format!(
                "Qin 趁敌舰露出破口补上一轮碎星点射，额外造成 Shield -{shield_loss} / Hull -{hull_loss}。"
            ));
        }
        Some("Lin") => {
            battle.player.accuracy_buff_ticks = battle.player.accuracy_buff_ticks.max(12);
            lines.push("Lin 利用航迹预判修正解算，锁定窗口被额外拉长。".to_string());
        }
        Some("Tallis") => {
            battle.player.weapon_charge_ticks = battle
                .player
                .fire_interval_ticks
                .saturating_sub(1)
                .max(battle.player.weapon_charge_ticks);
            lines.push("Tallis 抢到更顺的攻击窗口，下一轮主武器会更快开火。".to_string());
        }
        _ => {}
    }
}

fn apply_engineering_signature(battle: &mut BattleState, lines: &mut Vec<String>) {
    match battle.engineering_officer.name.as_deref() {
        Some("Venn") => {
            let before = battle.player.shield;
            let restore = 4 + battle.engineering_officer.skill / 2;
            battle.player.shield = (battle.player.shield + restore).min(battle.player.max_shield);
            let actual = battle.player.shield - before;
            if actual > 0 {
                lines.push(format!("Venn 先把热焊回路顶上去，护盾立即回升 {actual}。"));
            }
        }
        Some("Rho") => {
            let before = battle.player.hull;
            battle.player.hull = (battle.player.hull + 2).min(battle.player.max_hull);
            let actual = battle.player.hull - before;
            if actual > 0 {
                lines.push(format!("Rho 先行止血缝合，船体立即稳住 +{actual}。"));
            }
        }
        _ => {}
    }
}

fn apply_ewar_defense_signature(battle: &mut BattleState, lines: &mut Vec<String>) {
    match battle.ewar_officer.name.as_deref() {
        Some("Sera") => {
            battle.player.laser_immunity_ticks = battle.player.laser_immunity_ticks.max(10);
            lines.push("Sera 把偏转幕调到了更细的回声频段，抗激光窗口被延长。".to_string());
        }
        Some("Lin") => {
            battle.player.accuracy_buff_ticks = battle.player.accuracy_buff_ticks.max(6);
            lines.push("Lin 顺手修正了航迹折光，旗舰在规避时仍维持锁定把握。".to_string());
        }
        _ => {}
    }
}

fn apply_ewar_disrupt_signature(battle: &mut BattleState, lines: &mut Vec<String>) {
    match battle.ewar_officer.name.as_deref() {
        Some("Sera") => {
            battle.enemy.accuracy_debuff_ticks = battle.enemy.accuracy_debuff_ticks.max(10);
            lines.push("Sera 把杂波压成一堵墙，敌方火控会更久看不清你。".to_string());
        }
        Some("Mara") => {
            let before = battle.enemy.shield;
            battle.enemy.shield = (battle.enemy.shield - 3).max(0);
            let actual = before - battle.enemy.shield;
            lines.push(format!(
                "Mara 趁乱切入静潮频道，顺手拆掉敌舰护盾 {actual}。"
            ));
        }
        Some("Nox") => {
            battle.enemy.weapon_charge_ticks = 0;
            lines.push("Nox 让敌舰火控短暂失焦，下一轮火力节奏被重新拉慢。".to_string());
        }
        _ => {}
    }
}

fn apply_signature_strike(
    defender: &mut BattleShipState,
    damage: i32,
    pierce_armor: bool,
) -> (i32, i32) {
    let shield_loss = defender.shield.min(damage);
    defender.shield -= shield_loss;
    let residual = damage - shield_loss;
    if residual <= 0 {
        return (shield_loss, 0);
    }
    let hull_damage = if pierce_armor {
        residual.max(1)
    } else {
        (residual - defender.armor / 3).max(1)
    };
    let actual_hull_loss = defender.hull.min(hull_damage);
    defender.hull -= actual_hull_loss;
    (shield_loss, actual_hull_loss)
}

fn ship_fires_this_tick(ship: &mut BattleShipState) -> bool {
    ship.weapon_charge_ticks += 1;
    if ship.weapon_charge_ticks >= ship.fire_interval_ticks.max(1) {
        ship.weapon_charge_ticks = 0;
        true
    } else {
        false
    }
}

fn runtime_hit_chance(
    attacker: &BattleShipState,
    defender: &BattleShipState,
    enemy_intent: Option<EnemyIntent>,
) -> i32 {
    let intent_bonus = match enemy_intent {
        Some(EnemyIntent::Charge) => 5,
        Some(EnemyIntent::Jam) => 3,
        _ => 0,
    };
    let attacker_bonus = if attacker.accuracy_buff_ticks > 0 {
        12
    } else {
        0
    };
    let attacker_penalty = if attacker.accuracy_debuff_ticks > 0 {
        12
    } else {
        0
    };
    (58 + attacker.accuracy + attacker.sensor / 2 + intent_bonus + attacker_bonus
        - attacker_penalty
        - defender.maneuver
        - defender.ecm / 2)
        .clamp(25, 95)
}

fn runtime_damage(
    attacker: &BattleShipState,
    defender: &BattleShipState,
    hit: i32,
    _player_action: Option<BattleAction>,
    enemy_intent: Option<EnemyIntent>,
) -> i32 {
    let intent_bonus = match enemy_intent {
        Some(EnemyIntent::Volley) => 2,
        Some(EnemyIntent::Charge) => 3,
        Some(EnemyIntent::Jam) => 1,
        _ => 0,
    };
    let damage_bonus = if attacker.damage_buff_ticks > 0 { 3 } else { 0 };

    let defender_unit = BattleUnit {
        name: defender.name.clone(),
        role: defender.role.clone(),
        size_class: defender.size_class,
        hull: defender.max_hull,
        shield: defender.max_shield,
        armor: defender.armor,
        maneuver: defender.maneuver,
        accuracy: defender.accuracy,
        sensor: defender.sensor,
        ecm: defender.ecm,
        weapon_power: defender.weapon_power,
        weapon_type: defender.weapon_type,
        cargo_capacity: defender.cargo_capacity,
    };

    (attacker.weapon_power
        + damage_bonus
        + intent_bonus
        + weapon_modifier(attacker.weapon_type, &defender_unit)
        + hit / 12)
        .max(1)
}

fn apply_damage(
    attacker: &BattleShipState,
    defender: &mut BattleShipState,
    damage: i32,
) -> (i32, i32) {
    if attacker.weapon_type == WeaponType::Laser && defender.laser_immunity_ticks > 0 {
        return (0, 0);
    }

    let shield_loss = defender.shield.min(damage);
    defender.shield -= shield_loss;
    let residual = damage - shield_loss;
    if residual <= 0 {
        return (shield_loss, 0);
    }

    let hull_damage = (residual - defender.armor / 3).max(1);
    let actual_hull_loss = defender.hull.min(hull_damage);
    defender.hull -= actual_hull_loss;
    (shield_loss, actual_hull_loss)
}

fn finish_battle_victory(
    state: &mut GameState,
    battle: BattleState,
    mut lines: Vec<String>,
) -> String {
    let reward = 95 + super::mission_board_tier(state) as i32 * 25;
    let hull_after = battle.player.hull.clamp(1, state.ship.max_hull);
    state.ship.hull = hull_after;
    state.player.credits += reward;
    let rep_changes = vec![
        super::adjust_reputation(state, Faction::Federation, 1),
        super::adjust_reputation(state, Faction::BlackMarket, -1),
    ];
    super::push_history(
        state,
        EventKind::ChallengePirate,
        "海盗遭遇战：胜利".to_string(),
        reward,
        hull_after - state.ship.max_hull,
        0,
        0,
        rep_changes,
    );
    lines.push(format!("敌舰失去战斗能力。你赢了，获得 {} cr。", reward));
    lines.push("战斗已结束。".to_string());
    lines.join("\n")
}

fn finish_battle_defeat(
    state: &mut GameState,
    battle: BattleState,
    mut lines: Vec<String>,
) -> String {
    let hull_after = state.ship.max_hull / 2;
    let credit_loss = 24;
    state.ship.hull = hull_after;
    state.player.credits = (state.player.credits - credit_loss).max(0);
    let rep_changes = vec![
        super::adjust_reputation(state, Faction::Federation, -1),
        super::adjust_reputation(state, Faction::BlackMarket, 1),
    ];
    super::push_history(
        state,
        EventKind::ChallengePirate,
        format!("海盗遭遇战：失败，对手 {}", battle.enemy.name),
        -credit_loss,
        hull_after - state.ship.max_hull,
        0,
        0,
        rep_changes,
    );
    lines.push(format!(
        "旗舰失去战斗能力，紧急跳脱返航。损失 {} cr，船体降至 {}/{}。",
        credit_loss, hull_after, state.ship.max_hull
    ));
    lines.push("失败代价不大，修整后还可以再试。".to_string());
    lines.join("\n")
}

fn choose_enemy_intent(turn: u32, enemy: &BattleShipState) -> EnemyIntent {
    match (turn + enemy.weapon_power as u32 + enemy.maneuver as u32) % 4 {
        0 => EnemyIntent::Volley,
        1 => EnemyIntent::Brace,
        2 => EnemyIntent::Jam,
        _ => EnemyIntent::Charge,
    }
}

fn should_auto_retreat(ship: &BattleShipState) -> bool {
    ship.retreat_threshold > 0 && ship.hull * 100 <= ship.max_hull * ship.retreat_threshold
}

fn sync_ship_from_battle(state: &mut GameState, battle: &BattleState) {
    state.ship.hull = battle.player.hull.clamp(1, state.ship.max_hull);
}

fn battle_ship_state_from_unit(state: &GameState, unit: BattleUnit) -> BattleShipState {
    BattleShipState {
        name: unit.name,
        role: unit.role,
        size_class: unit.size_class,
        retreat_threshold: state.ship.combat.retreat_threshold,
        max_hull: unit.hull,
        hull: unit.hull,
        max_shield: unit.shield,
        shield: unit.shield,
        armor: unit.armor,
        maneuver: unit.maneuver,
        accuracy: unit.accuracy,
        sensor: unit.sensor,
        ecm: unit.ecm,
        weapon_power: unit.weapon_power,
        weapon_type: unit.weapon_type,
        cargo_capacity: unit.cargo_capacity,
        weapon_charge_ticks: 0,
        fire_interval_ticks: fire_interval_ticks(unit.weapon_type),
        accuracy_buff_ticks: 0,
        damage_buff_ticks: 0,
        repair_ticks: 0,
        laser_immunity_ticks: 0,
        accuracy_debuff_ticks: 0,
    }
}

fn fire_interval_ticks(weapon_type: WeaponType) -> u32 {
    match weapon_type {
        WeaponType::Laser => 2,
        WeaponType::Kinetic => 3,
        WeaponType::Missile => 4,
        WeaponType::Ion => 3,
    }
}

fn assigned_officer(state: &GameState, target: Option<&str>) -> BattleOfficerState {
    if let Some(name) = target
        && let Some(member) = state
            .player
            .crew
            .iter()
            .find(|member| member.name.eq_ignore_ascii_case(name))
    {
        return BattleOfficerState {
            name: Some(member.name.clone()),
            skill: member.skill,
        };
    }
    BattleOfficerState::default()
}

fn format_battle_setup_summary(state: &GameState) -> String {
    format!(
        "武器 {} | 防御 {} | 战术 {} | 撤退阈值 {}%\n火控 {} | 工程 {} | 电战 {}\n默认出征 {} | 编制点评 {}",
        state.ship.combat.weapon_type.label(),
        state.ship.combat.defense_profile.label(),
        state.ship.combat.tactic.label(),
        state.ship.combat.retreat_threshold,
        assignment_name(state.ship.combat.crew_assignments.gunnery.as_deref()),
        assignment_name(state.ship.combat.crew_assignments.engineering.as_deref()),
        assignment_name(state.ship.combat.crew_assignments.ewar.as_deref()),
        if state.ship.default_sortie_crew.is_empty() {
            "未配置".to_string()
        } else {
            state.ship.default_sortie_crew.join(" / ")
        },
        battle_roster_synergy_text(state)
    )
}

fn battle_roster_synergy_text(state: &GameState) -> String {
    if state.ship.default_sortie_crew.is_empty() {
        return "未配置默认出征，当前难以形成稳定 build".to_string();
    }

    let synergy = sortie_synergy(state);

    let pressure_note = match state.ship.combat.weapon_type {
        WeaponType::Laser if synergy.defense + synergy.control >= 2 => "更适合护盾消耗和能量拖战",
        WeaponType::Kinetic if synergy.offense >= 1 => "更适合破盾后的动能斩杀",
        WeaponType::Missile if synergy.offense + synergy.control >= 2 => "更适合快攻先手与节奏抢占",
        WeaponType::Ion if synergy.control >= 1 => "更适合控制压制和系统打断",
        _ => "当前编制和武器契合一般",
    };

    let risk_note = if synergy.defense == 0 && state.ship.combat.tactic == BattleTactic::Defensive {
        "，但防御位偏弱，稳守会比较虚"
    } else if synergy.match_count <= 1 {
        "，但后勤位偏多，正面硬仗会吃亏"
    } else {
        ""
    };

    format!(
        "{pressure_note}（匹配 {}，输出 +{} / 生存 +{} / 控制 +{}）{risk_note}",
        synergy.match_count, synergy.offense, synergy.defense, synergy.control
    )
}

fn sortie_synergy(state: &GameState) -> SortieSynergy {
    let mut synergy = SortieSynergy::default();

    for name in &state.ship.default_sortie_crew {
        let Some(member) = state
            .player
            .crew
            .iter()
            .find(|member| member.name.eq_ignore_ascii_case(name))
        else {
            continue;
        };

        if member
            .build_focus
            .contains(weapon_keyword(state.ship.combat.weapon_type))
        {
            synergy.match_count += 1;
            match state.ship.combat.weapon_type {
                WeaponType::Laser => synergy.defense += 1,
                WeaponType::Kinetic => synergy.offense += 1,
                WeaponType::Missile => synergy.offense += 1,
                WeaponType::Ion => synergy.control += 1,
            }
        }
        if member
            .build_focus
            .contains(tactic_keyword(state.ship.combat.tactic))
        {
            synergy.match_count += 1;
            match state.ship.combat.tactic {
                BattleTactic::Aggressive => synergy.offense += 1,
                BattleTactic::Balanced => synergy.coordination += 1,
                BattleTactic::Defensive => synergy.defense += 1,
                BattleTactic::Disruptive => synergy.control += 1,
            }
        }
        if member
            .build_focus
            .contains(loadout_keyword(state.ship.loadout))
        {
            synergy.match_count += 1;
            synergy.coordination += 1;
        }

        match member.preferred_station {
            crate::model::CrewStation::Gunnery => synergy.offense += 1,
            crate::model::CrewStation::Engineering => synergy.defense += 1,
            crate::model::CrewStation::Ewar => synergy.control += 1,
            crate::model::CrewStation::Navigation => synergy.coordination += 1,
            crate::model::CrewStation::Logistics => synergy.defense += 1,
            crate::model::CrewStation::Flexible => synergy.coordination += 1,
        }
    }

    synergy.coordination = (synergy.coordination + synergy.match_count / 2).min(4);
    synergy.offense = synergy.offense.min(4);
    synergy.defense = synergy.defense.min(4);
    synergy.control = synergy.control.min(4);
    synergy
}

fn weapon_keyword(weapon: WeaponType) -> &'static str {
    match weapon {
        WeaponType::Laser => "激光",
        WeaponType::Kinetic => "动能",
        WeaponType::Missile => "导弹",
        WeaponType::Ion => "离子",
    }
}

fn tactic_keyword(tactic: BattleTactic) -> &'static str {
    match tactic {
        BattleTactic::Aggressive => "快攻",
        BattleTactic::Balanced => "均衡",
        BattleTactic::Defensive => "拖战",
        BattleTactic::Disruptive => "控制",
    }
}

fn loadout_keyword(loadout: Loadout) -> &'static str {
    match loadout {
        Loadout::Balanced => "均衡",
        Loadout::Combat => "战斗",
        Loadout::Cargo => "货运",
    }
}

fn parse_weapon_type(value: &str) -> Result<WeaponType> {
    Ok(match value {
        "laser" => WeaponType::Laser,
        "kinetic" => WeaponType::Kinetic,
        "missile" => WeaponType::Missile,
        "ion" => WeaponType::Ion,
        _ => bail!("武器只支持 laser / kinetic / missile / ion"),
    })
}

fn parse_defense_profile(value: &str) -> Result<DefenseProfile> {
    Ok(match value {
        "balanced" => DefenseProfile::Balanced,
        "shield" => DefenseProfile::Shield,
        "armor" => DefenseProfile::Armor,
        "ecm" => DefenseProfile::Ecm,
        _ => bail!("防御只支持 balanced / shield / armor / ecm"),
    })
}

fn parse_tactic(value: &str) -> Result<BattleTactic> {
    Ok(match value {
        "aggressive" => BattleTactic::Aggressive,
        "balanced" => BattleTactic::Balanced,
        "defensive" => BattleTactic::Defensive,
        "disruptive" => BattleTactic::Disruptive,
        _ => bail!("战术只支持 aggressive / balanced / defensive / disruptive"),
    })
}

fn assigned_skill_bonus(state: &GameState, target: Option<&str>) -> i32 {
    target
        .and_then(|name| {
            state
                .player
                .crew
                .iter()
                .find(|member| member.name.eq_ignore_ascii_case(name))
        })
        .map(|member| member.skill)
        .unwrap_or(0)
}

fn assignment_name(target: Option<&str>) -> &str {
    target.unwrap_or("空缺")
}

fn assignment_slot_label(slot: &str) -> Result<&'static str> {
    Ok(match slot {
        "gunnery" | "fire_control" => "火控官",
        "engineering" | "engineer" => "工程官",
        "ewar" | "electronic" => "电子战官",
        _ => bail!("岗位只支持 gunnery / engineering / ewar"),
    })
}

fn assignment_flavor(slot_label: &str, role: &str) -> &'static str {
    match (slot_label, role) {
        ("火控官", "战术炮手") => "这类人才很适合把火力压实。",
        ("工程官", "推进工程师") => "工程底子够硬，生存表现会更稳。",
        ("电子战官", "传感分析员") => "传感和干扰能力会被明显拉起来。",
        _ => "这个岗位已经生效，后面可以继续围绕他调 build。",
    }
}

fn gunnery_accuracy_ticks(name: Option<&str>) -> u32 {
    match name {
        Some("Lin") => 12,
        _ => 8,
    }
}

fn gunnery_damage_ticks(name: Option<&str>) -> u32 {
    match name {
        Some("Qin") => 10,
        _ => 8,
    }
}

fn gunnery_cooldown_ticks(name: Option<&str>) -> u32 {
    match name {
        Some("Tallis") => 28,
        _ => 32,
    }
}

fn engineering_repair_ticks(name: Option<&str>) -> u32 {
    match name {
        Some("Tao") => 10,
        _ => 8,
    }
}

fn engineering_cooldown_ticks(name: Option<&str>) -> u32 {
    match name {
        Some("Venn") => 32,
        Some("Rho") => 30,
        _ => 36,
    }
}

fn engineering_shield_bonus(name: Option<&str>) -> i32 {
    match name {
        Some("Venn") => 1,
        _ => 0,
    }
}

fn engineering_hull_gain(repair_ticks: u32, name: Option<&str>) -> i32 {
    match name {
        Some("Tao") => 1,
        Some("Rho") => {
            if repair_ticks % 2 == 0 {
                1
            } else {
                0
            }
        }
        _ => {
            if repair_ticks % 3 == 0 {
                1
            } else {
                0
            }
        }
    }
}

fn ewar_defense_ticks(name: Option<&str>) -> u32 {
    match name {
        Some("Sera") => 10,
        _ => 8,
    }
}

fn ewar_disrupt_ticks(name: Option<&str>) -> u32 {
    match name {
        Some("Sera") => 10,
        Some("Nox") => 9,
        _ => 8,
    }
}

fn ewar_cooldown_ticks(name: Option<&str>, defensive_cast: bool) -> u32 {
    match (name, defensive_cast) {
        (Some("Sera"), true) => 36,
        (Some("Mara"), false) => 28,
        (Some("Nox"), false) => 28,
        (_, true) => 40,
        _ => 32,
    }
}

fn gunnery_skill_name(name: Option<&str>) -> &'static str {
    match name {
        Some("Qin") => "碎星校准",
        Some("Lin") => "航解锁定",
        Some("Tallis") => "顺风标定",
        _ => "锁定窗口",
    }
}

fn engineering_skill_name(name: Option<&str>) -> &'static str {
    match name {
        Some("Tao") => "应急焊接",
        Some("Venn") => "热焊回路",
        Some("Rho") => "止损缝合",
        _ => "紧急抢修",
    }
}

fn ewar_defense_skill_name(name: Option<&str>) -> &'static str {
    match name {
        Some("Sera") => "回声偏转幕",
        Some("Lin") => "航迹折光",
        _ => "偏转帷幕",
    }
}

fn ewar_disrupt_skill_name(name: Option<&str>) -> &'static str {
    match name {
        Some("Sera") => "回声噪暴",
        Some("Mara") => "静潮扰频",
        Some("Nox") => "三号门静默",
        _ => "干扰脉冲",
    }
}

fn format_battle_unit(unit: &BattleUnit) -> String {
    format!(
        "{} | {} | 规模 {} | Hull {} | Shield {} | Armor {} | Maneuver {} | Aim {} | Sensor {} | ECM {} | Fire {} | Cargo {} | {}",
        unit.name,
        unit.role,
        unit.size_class.label(),
        unit.hull,
        unit.shield,
        unit.armor,
        unit.maneuver,
        unit.accuracy,
        unit.sensor,
        unit.ecm,
        unit.weapon_power,
        unit.cargo_capacity,
        unit.weapon_type.label()
    )
}

fn format_runtime_ship(unit: &BattleShipState) -> String {
    format!(
        "{} | {} | {} | Hull {}/{} | Shield {}/{} | Armor {} | Maneuver {} | Fire {} | {} | Retreat {}%",
        unit.name,
        unit.role,
        unit.size_class.label(),
        unit.hull,
        unit.max_hull,
        unit.shield,
        unit.max_shield,
        unit.armor,
        unit.maneuver,
        unit.weapon_power,
        unit.weapon_type.label(),
        unit.retreat_threshold
    )
}

fn format_effects_line(label: &str, ship: &BattleShipState) -> String {
    let mut effects = Vec::new();
    if ship.accuracy_buff_ticks > 0 {
        effects.push(format!("锁定 {}t", ship.accuracy_buff_ticks));
    }
    if ship.damage_buff_ticks > 0 {
        effects.push(format!("火力窗 {}t", ship.damage_buff_ticks));
    }
    if ship.repair_ticks > 0 {
        effects.push(format!("抢修 {}t", ship.repair_ticks));
    }
    if ship.laser_immunity_ticks > 0 {
        effects.push(format!("抗激光 {}t", ship.laser_immunity_ticks));
    }
    if ship.accuracy_debuff_ticks > 0 {
        effects.push(format!("受干扰 {}t", ship.accuracy_debuff_ticks));
    }
    if effects.is_empty() {
        format!("{label}：无")
    } else {
        format!("{label}：{}", effects.join(" | "))
    }
}

fn real_now_ms() -> i64 {
    (::time::OffsetDateTime::now_utc().unix_timestamp_nanos() / 1_000_000) as i64
}
