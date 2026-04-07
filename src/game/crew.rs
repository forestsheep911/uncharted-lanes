use anyhow::{Result, bail};
use rand::prelude::IndexedRandom;

use crate::model::{
    BattleTactic, CrewDiscipline, CrewMember, CrewRarity, CrewStation, DefenseProfile, EventKind,
    Faction, GameState, Loadout, MissionStatus, RecruitCandidate, WeaponType,
};

pub fn crew_text(state: &GameState) -> String {
    let mut lines = vec![
        "== 船员名单 ==".to_string(),
        "这些人不是为了同一个理想上船的，但现在都靠这条船吃饭。".to_string(),
    ];
    for member in &state.player.crew {
        let battle_tag = if state
            .ship
            .combat
            .crew_assignments
            .gunnery
            .as_deref()
            .is_some_and(|name| name.eq_ignore_ascii_case(&member.name))
        {
            " | 战斗岗位 火控官"
        } else if state
            .ship
            .combat
            .crew_assignments
            .engineering
            .as_deref()
            .is_some_and(|name| name.eq_ignore_ascii_case(&member.name))
        {
            " | 战斗岗位 工程官"
        } else if state
            .ship
            .combat
            .crew_assignments
            .ewar
            .as_deref()
            .is_some_and(|name| name.eq_ignore_ascii_case(&member.name))
        {
            " | 战斗岗位 电子战官"
        } else {
            ""
        };
        lines.push(format!(
            "{}{} | {} {} | 岗位 {} | 职位 {} | 技能 {}/{} | 周薪 {} cr | 特性 {} | 适配 {}{}",
            member.name,
            display_epithet(&member.epithet),
            member.rarity.label(),
            member.discipline.label(),
            member.preferred_station.label(),
            member.role,
            member.skill,
            member.skill_ceiling,
            member.weekly_pay,
            member.trait_summary,
            member.build_focus,
            battle_tag
        ));
    }
    lines.push("战斗岗位可用：`assign gunnery <名字>` / `assign engineering <名字>` / `assign ewar <名字>`".to_string());
    lines.push(format!("总技能：{}", super::crew_total_skill(state)));
    lines.push(format!(
        "编制：已雇佣 {} / 船舱容量 {} | 出征位 {}",
        state.player.crew.len(),
        state.ship.crew_capacity,
        state.ship.active_crew_slots
    ));
    lines.push(format!("默认出征：{}", sortie_roster_summary(state)));
    lines.join("\n")
}

pub fn sortie_text(state: &GameState) -> String {
    let mut lines = vec![
        "== 默认出征编制 ==".to_string(),
        format!(
            "当前：{} / {}",
            state.ship.default_sortie_crew.len(),
            state.ship.active_crew_slots
        ),
        format!("名单：{}", sortie_roster_summary(state)),
        "命令：sortie add <名字> / sortie remove <名字> / sortie clear / sortie auto".to_string(),
        "".to_string(),
        "可选船员：".to_string(),
    ];
    for member in &state.player.crew {
        let selected = state
            .ship
            .default_sortie_crew
            .iter()
            .any(|name| name.eq_ignore_ascii_case(&member.name));
        lines.push(format!(
            "{}{} | {} | {} | 技能 {}/{} | 适配 {}{}",
            member.name,
            display_epithet(&member.epithet),
            member.preferred_station.label(),
            member.discipline.label(),
            member.skill,
            member.skill_ceiling,
            member.build_focus,
            if selected { " | 已编入" } else { "" }
        ));
    }
    lines.join("\n")
}

pub fn configure_sortie(
    state: &mut GameState,
    action: Option<&str>,
    target: Option<&str>,
) -> Result<String> {
    match (action, target) {
        (None, None) => Ok(sortie_text(state)),
        (Some("clear"), None) => {
            state.ship.default_sortie_crew.clear();
            Ok("已清空默认出征编制。".to_string())
        }
        (Some("auto"), None) => {
            auto_fill_sortie_roster(state);
            Ok(format!(
                "已按岗位自动编组：{}。",
                sortie_roster_summary(state)
            ))
        }
        (Some("add"), Some(name)) => add_sortie_member(state, name),
        (Some("remove"), Some(name)) => remove_sortie_member(state, name),
        _ => bail!(
            "用法：sortie | sortie add <名字> | sortie remove <名字> | sortie clear | sortie auto"
        ),
    }
}

pub fn recruits_text(state: &GameState) -> String {
    let mut lines = vec![
        "== 人才线索 ==".to_string(),
        "边境上很少有人真在找归宿，更多是在找一条暂时还能开的船。".to_string(),
    ];
    for candidate in &state.recruits {
        lines.push(format!(
            "#{:02} {}「{}」 | {} {} | 岗位 {} | 职位 {} | 技能 {}/{} | 周薪 {} cr | 签约价 {} cr | 出身 {} | 特性 {}",
            candidate.id,
            candidate.name,
            candidate.epithet,
            candidate.rarity.label(),
            candidate.discipline.label(),
            candidate.preferred_station.label(),
            candidate.role,
            candidate.skill,
            candidate.skill_ceiling,
            candidate.weekly_pay,
            candidate.signing_cost,
            candidate.faction_hint.label(),
            candidate.trait_summary
        ));
    }
    if state.recruits.is_empty() {
        lines.push("当前没有可接触的人才，输入 `recruits refresh` 刷新名单。".to_string());
    } else {
        lines.push(
            "输入 `visit <id>` 了解背景，输入 `visit all` 浏览全部，输入 `recruit <id>` 尝试招募。"
                .to_string(),
        );
    }
    lines.join("\n")
}

pub fn ensure_runtime_content(state: &mut GameState) {
    if state.recruits.is_empty() {
        refill_recruits(state);
    }
}

pub fn visit_recruit(state: &GameState, target: &str) -> Result<String> {
    if target.eq_ignore_ascii_case("all") {
        let mut lines = vec!["== 人才拜访汇总 ==".to_string()];
        for candidate in &state.recruits {
            lines.push(render_candidate(candidate));
        }
        return Ok(lines.join("\n\n"));
    }

    let recruit_id = target.parse::<u32>()?;
    let Some(candidate) = state
        .recruits
        .iter()
        .find(|candidate| candidate.id == recruit_id)
    else {
        bail!("找不到人才 #{recruit_id}");
    };

    Ok(render_candidate(candidate))
}

pub fn recruit_candidate(state: &mut GameState, recruit_id: u32) -> Result<String> {
    let Some(index) = state
        .recruits
        .iter()
        .position(|candidate| candidate.id == recruit_id)
    else {
        bail!("找不到人才 #{recruit_id}");
    };
    let candidate = state.recruits[index].clone();

    if state.player.credits < candidate.signing_cost {
        bail!(
            "资金不足，招募 {} 需要 {} cr",
            candidate.name,
            candidate.signing_cost
        );
    }

    state.player.credits -= candidate.signing_cost;
    state.player.crew.push(CrewMember {
        name: candidate.name.clone(),
        epithet: candidate.epithet.clone(),
        role: candidate.role.clone(),
        skill: candidate.skill,
        rarity: candidate.rarity,
        discipline: candidate.discipline,
        preferred_station: candidate.preferred_station,
        trait_summary: candidate.trait_summary.clone(),
        build_focus: candidate.build_focus.clone(),
        counters: candidate.counters.clone(),
        countered_by: candidate.countered_by.clone(),
        weekly_pay: candidate.weekly_pay,
        skill_ceiling: candidate.skill_ceiling,
    });
    let rep_change = super::adjust_reputation(state, candidate.faction_hint, 1);
    state.recruits.remove(index);
    refill_recruits(state);
    super::push_history(
        state,
        EventKind::RecruitSpecialist,
        format!("招募人才：{}「{}」", candidate.name, candidate.epithet),
        -candidate.signing_cost,
        0,
        0,
        0,
        vec![rep_change],
    );
    Ok(format!(
        "已和 {}「{}」谈妥条件，对方决定上船。{} {}，职位 {}，技能 {}。",
        candidate.name,
        candidate.epithet,
        candidate.rarity.label(),
        candidate.discipline.label(),
        candidate.role,
        candidate.skill
    ))
}

pub fn refresh_recruits(state: &mut GameState) -> String {
    state.recruits.clear();
    refill_recruits(state);
    "已刷新人才线索。".to_string()
}

pub fn refill_recruits(state: &mut GameState) {
    while state.recruits.len() < 3 {
        state
            .recruits
            .push(generate_recruit_candidate(state.next_recruit_id));
        state.next_recruit_id += 1;
    }
}

pub fn talk_text(state: &GameState, target: Option<&str>) -> Result<String> {
    let Some(target) = target else {
        let names = state
            .player
            .crew
            .iter()
            .map(|member| member.name.as_str())
            .collect::<Vec<_>>()
            .join(" / ");
        return Ok(format!(
            "== 船员通信 ==\n可对话对象：{}\n输入 `talk <名字>` 单独交谈，或输入 `talk all` 听全员对当前处境的反馈。",
            names
        ));
    };

    if target.eq_ignore_ascii_case("all") {
        let mut lines = vec!["== 船员通信 ==".to_string()];
        for member in &state.player.crew {
            lines.push(render_crew_dialogue(state, member));
        }
        return Ok(lines.join("\n"));
    }

    let Some(member) = state
        .player
        .crew
        .iter()
        .find(|member| member.name.eq_ignore_ascii_case(target))
    else {
        bail!("找不到船员 `{target}`，输入 `crew` 查看名单");
    };

    Ok(format!(
        "== 船员通信 ==\n{}",
        render_crew_dialogue(state, member)
    ))
}

fn render_candidate(candidate: &RecruitCandidate) -> String {
    format!(
        "== 拜访记录 ==\n{}「{}」\n稀有度：{}\n定位：{}\n推荐岗位：{}\n职位：{}\n技能：{}/{}\n周薪：{} cr\n特性：{}\n适配 build：{}\n擅长压制：{}\n容易被：{}\n签约价：{} cr\n熟悉势力：{}\n背景：{}",
        candidate.name,
        candidate.epithet,
        candidate.rarity.label(),
        candidate.discipline.label(),
        candidate.preferred_station.label(),
        candidate.role,
        candidate.skill,
        candidate.skill_ceiling,
        candidate.weekly_pay,
        candidate.trait_summary,
        candidate.build_focus,
        candidate.counters,
        candidate.countered_by,
        candidate.signing_cost,
        candidate.faction_hint.label(),
        candidate.bio
    )
}

fn generate_recruit_candidate(id: u32) -> RecruitCandidate {
    let mut rng = rand::rng();
    let candidates = [
        (
            "Qin",
            "碎星枪手",
            "战术炮手",
            4,
            CrewRarity::Rare,
            CrewDiscipline::Gunnery,
            CrewStation::Gunnery,
            "斩杀型火控，擅长把破口放大成致命伤。",
            "动能斩杀、破盾后追击、高爆发 build",
            "重甲慢船、护盾已破的目标",
            "高规避、强干扰、快攻先手",
            10,
            8,
            140,
            Faction::Federation,
            "曾在联邦边境护航队服役，擅长在混战里找准最值钱的目标。",
        ),
        (
            "Mara",
            "静潮",
            "走私联络员",
            4,
            CrewRarity::Rare,
            CrewDiscipline::Ewar,
            CrewStation::Ewar,
            "擅长拆盾与制造短暂混乱。",
            "拆盾扰频、离子压制、游击流",
            "护盾堆叠、慢热炮舰",
            "高稳定工程、抗干扰舰",
            9,
            7,
            135,
            Faction::BlackMarket,
            "常年在黑市航道做接头人，知道哪些检查站只是看起来很认真。",
        ),
        (
            "Rho",
            "旧码头医生",
            "舰医",
            3,
            CrewRarity::Rare,
            CrewDiscipline::Engineering,
            CrewStation::Engineering,
            "偏船体修复，能把濒危状态稳住。",
            "装甲拖战、损管续命、稳守流",
            "持续消耗、低斩杀压力",
            "连续爆发、穿甲重击",
            8,
            7,
            110,
            Faction::FringeStation,
            "在边境站给矿工和佣兵缝过太多伤口，习惯了恶劣环境。",
        ),
        (
            "Ives",
            "账本",
            "货运管事",
            3,
            CrewRarity::Common,
            CrewDiscipline::Logistics,
            CrewStation::Logistics,
            "偏后勤与货运，对经营位更有价值。",
            "货运 build、后台收益、长续航",
            "资源焦灼、长线运营",
            "短局爆发、正面硬仗",
            6,
            5,
            105,
            Faction::TradeUnion,
            "以前替商盟跑中转账册，最擅长把一船货塞得刚刚好。",
        ),
        (
            "Sera",
            "回声",
            "传感分析员",
            5,
            CrewRarity::Epic,
            CrewDiscipline::Ewar,
            CrewStation::Ewar,
            "强控型电战，能延长干扰和偏转窗口。",
            "离子控制、抗能量、节奏压制",
            "激光压盾、慢充能大炮",
            "高稳定抗控、快速斩杀",
            14,
            10,
            175,
            Faction::Federation,
            "对信号噪声极其敏感，能从杂波里揪出真正危险的目标。",
        ),
        (
            "Venn",
            "热焊",
            "推进工程师",
            4,
            CrewRarity::Rare,
            CrewDiscipline::Engineering,
            CrewStation::Engineering,
            "偏护盾与热管理，适合续航拖战。",
            "护盾续航、能量防御、拖战流",
            "激光消耗、低穿甲火力",
            "动能破甲、导弹爆发",
            10,
            8,
            150,
            Faction::FringeStation,
            "在报废船坞里长大，对老旧引擎的脾气比对人还熟。",
        ),
        (
            "Nox",
            "三号门",
            "黑市谈判手",
            5,
            CrewRarity::Epic,
            CrewDiscipline::Ewar,
            CrewStation::Ewar,
            "节奏型电战，擅长打断敌舰火力循环。",
            "节奏打断、导弹反制、控充能流",
            "依赖齐射和充能窗口的 build",
            "稳定持续火力、低充能依赖舰",
            14,
            10,
            180,
            Faction::BlackMarket,
            "在最难缠的买家之间活下来的人，通常都懂什么时候该沉默。",
        ),
        (
            "Tallis",
            "顺风耳",
            "航务协调员",
            4,
            CrewRarity::Rare,
            CrewDiscipline::Navigation,
            CrewStation::Navigation,
            "偏节奏与窗口抢占，让主武器更早入场。",
            "快攻突击、导弹快开、先手流",
            "慢启动重炮、笨重舰体",
            "高精度反快攻、强防爆发",
            9,
            8,
            145,
            Faction::TradeUnion,
            "认识不少港区调度员，善于替船队抢到更顺手的离港窗口。",
        ),
    ];
    let (
        name,
        epithet,
        role,
        skill,
        rarity,
        discipline,
        preferred_station,
        trait_summary,
        build_focus,
        counters,
        countered_by,
        weekly_pay,
        skill_ceiling,
        signing_cost,
        faction_hint,
        bio,
    ) = candidates.choose(&mut rng).expect("recruit choices");

    RecruitCandidate {
        id,
        name: (*name).to_string(),
        epithet: (*epithet).to_string(),
        role: (*role).to_string(),
        skill: *skill,
        rarity: *rarity,
        discipline: *discipline,
        preferred_station: *preferred_station,
        trait_summary: (*trait_summary).to_string(),
        build_focus: (*build_focus).to_string(),
        counters: (*counters).to_string(),
        countered_by: (*countered_by).to_string(),
        weekly_pay: *weekly_pay,
        skill_ceiling: *skill_ceiling,
        signing_cost: *signing_cost,
        faction_hint: *faction_hint,
        bio: (*bio).to_string(),
    }
}

fn display_epithet(epithet: &str) -> String {
    if epithet.is_empty() {
        String::new()
    } else {
        format!("「{}」", epithet)
    }
}

fn sortie_roster_summary(state: &GameState) -> String {
    if state.ship.default_sortie_crew.is_empty() {
        "未配置".to_string()
    } else {
        state.ship.default_sortie_crew.join(" / ")
    }
}

fn add_sortie_member(state: &mut GameState, name: &str) -> Result<String> {
    if state.ship.default_sortie_crew.len() >= state.ship.active_crew_slots {
        bail!(
            "默认出征编制已满，当前上限为 {} 人",
            state.ship.active_crew_slots
        );
    }
    let Some(member) = state
        .player
        .crew
        .iter()
        .find(|member| member.name.eq_ignore_ascii_case(name))
    else {
        bail!("找不到船员 `{name}`，输入 `crew` 查看名单");
    };
    if state
        .ship
        .default_sortie_crew
        .iter()
        .any(|selected| selected.eq_ignore_ascii_case(&member.name))
    {
        bail!("{} 已在默认出征编制中", member.name);
    }
    state.ship.default_sortie_crew.push(member.name.clone());
    Ok(format!(
        "{} 已加入默认出征编制。当前：{}",
        member.name,
        sortie_roster_summary(state)
    ))
}

fn remove_sortie_member(state: &mut GameState, name: &str) -> Result<String> {
    let Some(index) = state
        .ship
        .default_sortie_crew
        .iter()
        .position(|selected| selected.eq_ignore_ascii_case(name))
    else {
        bail!("默认出征编制里没有 `{name}`");
    };
    let removed = state.ship.default_sortie_crew.remove(index);
    Ok(format!(
        "{} 已移出默认出征编制。当前：{}",
        removed,
        sortie_roster_summary(state)
    ))
}

fn auto_fill_sortie_roster(state: &mut GameState) {
    let mut ranked = state.player.crew.iter().collect::<Vec<_>>();
    ranked.sort_by(|a, b| {
        sortie_fit_score(b, state)
            .cmp(&sortie_fit_score(a, state))
            .then_with(|| b.skill.cmp(&a.skill))
            .then_with(|| a.name.cmp(&b.name))
    });

    let mut picks = Vec::new();
    for preferred in preferred_station_order(state) {
        if picks.len() >= state.ship.active_crew_slots {
            break;
        }
        if let Some(member) = ranked.iter().find(|member| {
            member.preferred_station == preferred
                && !picks
                    .iter()
                    .any(|selected: &String| selected.eq_ignore_ascii_case(&member.name))
        }) {
            picks.push(member.name.clone());
        }
    }
    for member in ranked {
        if picks.len() >= state.ship.active_crew_slots {
            break;
        }
        if !picks
            .iter()
            .any(|selected| selected.eq_ignore_ascii_case(&member.name))
        {
            picks.push(member.name.clone());
        }
    }
    state.ship.default_sortie_crew = picks;
}

fn preferred_station_order(state: &GameState) -> Vec<CrewStation> {
    let mut order = Vec::new();
    push_station(
        &mut order,
        weapon_primary_station(state.ship.combat.weapon_type),
    );
    push_station(&mut order, tactic_primary_station(state.ship.combat.tactic));
    push_station(
        &mut order,
        defense_primary_station(state.ship.combat.defense_profile),
    );
    push_station(&mut order, loadout_primary_station(state.ship.loadout));
    for station in [
        CrewStation::Gunnery,
        CrewStation::Engineering,
        CrewStation::Ewar,
        CrewStation::Navigation,
        CrewStation::Logistics,
        CrewStation::Flexible,
    ] {
        push_station(&mut order, station);
    }
    order
}

fn push_station(order: &mut Vec<CrewStation>, station: CrewStation) {
    if !order.contains(&station) {
        order.push(station);
    }
}

fn sortie_fit_score(member: &CrewMember, state: &GameState) -> i32 {
    let mut score = member.skill * 10;

    score += station_match_score(
        member.preferred_station,
        weapon_primary_station(state.ship.combat.weapon_type),
        18,
    );
    score += station_match_score(
        member.preferred_station,
        tactic_primary_station(state.ship.combat.tactic),
        14,
    );
    score += station_match_score(
        member.preferred_station,
        defense_primary_station(state.ship.combat.defense_profile),
        10,
    );
    score += station_match_score(
        member.preferred_station,
        loadout_primary_station(state.ship.loadout),
        8,
    );

    let focus = member.build_focus.as_str();
    for keyword in build_keywords(state) {
        if focus.contains(keyword) {
            score += 6;
        }
    }

    if member.preferred_station == CrewStation::Flexible {
        score += 4;
    }
    score
}

fn station_match_score(actual: CrewStation, expected: CrewStation, points: i32) -> i32 {
    if actual == expected { points } else { 0 }
}

fn weapon_primary_station(weapon: WeaponType) -> CrewStation {
    match weapon {
        WeaponType::Laser => CrewStation::Engineering,
        WeaponType::Kinetic => CrewStation::Gunnery,
        WeaponType::Missile => CrewStation::Navigation,
        WeaponType::Ion => CrewStation::Ewar,
    }
}

fn tactic_primary_station(tactic: BattleTactic) -> CrewStation {
    match tactic {
        BattleTactic::Aggressive => CrewStation::Gunnery,
        BattleTactic::Balanced => CrewStation::Flexible,
        BattleTactic::Defensive => CrewStation::Engineering,
        BattleTactic::Disruptive => CrewStation::Ewar,
    }
}

fn defense_primary_station(defense: DefenseProfile) -> CrewStation {
    match defense {
        DefenseProfile::Balanced => CrewStation::Flexible,
        DefenseProfile::Shield | DefenseProfile::Armor => CrewStation::Engineering,
        DefenseProfile::Ecm => CrewStation::Ewar,
    }
}

fn loadout_primary_station(loadout: Loadout) -> CrewStation {
    match loadout {
        Loadout::Balanced => CrewStation::Flexible,
        Loadout::Combat => CrewStation::Gunnery,
        Loadout::Cargo => CrewStation::Logistics,
    }
}

fn build_keywords(state: &GameState) -> Vec<&'static str> {
    let mut words = Vec::new();
    match state.ship.combat.weapon_type {
        WeaponType::Laser => words.extend(["激光", "压盾", "能量防御"]),
        WeaponType::Kinetic => words.extend(["动能", "斩杀", "穿甲"]),
        WeaponType::Missile => words.extend(["导弹", "快攻", "先手"]),
        WeaponType::Ion => words.extend(["离子", "控制", "压制"]),
    }
    match state.ship.combat.tactic {
        BattleTactic::Aggressive => words.extend(["爆发", "快攻", "斩杀"]),
        BattleTactic::Balanced => words.extend(["续航", "均衡"]),
        BattleTactic::Defensive => words.extend(["拖战", "稳守", "续航"]),
        BattleTactic::Disruptive => words.extend(["控制", "打断", "压制"]),
    }
    match state.ship.loadout {
        Loadout::Balanced => words.push("均衡"),
        Loadout::Combat => words.extend(["爆发", "战斗"]),
        Loadout::Cargo => words.extend(["货运", "长续航"]),
    }
    words
}

fn render_crew_dialogue(state: &GameState, member: &CrewMember) -> String {
    let mut rng = rand::rng();
    let base_pool = role_dialogue_pool(member.role.as_str());
    let base = base_pool
        .choose(&mut rng)
        .expect("role dialogue choices")
        .to_string();
    let contextual = contextual_dialogue_pool(state, member);
    let context_line = contextual.choose(&mut rng).copied();

    match context_line {
        Some(extra) => format!("{}：{}\n{}：{}", member.name, base, member.name, extra),
        None => format!("{}：{}", member.name, base),
    }
}

fn role_dialogue_pool(role: &str) -> &'static [&'static str] {
    match role {
        "领航员" => &[
            "边境上没有绝对安全的航路，只有代价还算能接受的那条。",
            "航线我已经重新算过三遍了，除非宇宙今天改规则，不然我们不会迷路。",
            "只要你一句话，我就能把这艘船从拥堵航道里拽出去。",
            "前方星门流量有点高，但还没高到让我头疼。",
            "我盯着航图的时候，整艘船都会安静一点。",
            "边境航线看着乱，其实每一条险路都有自己的脾气。",
            "想赚钱就别怕绕路，真正贵的是撞上麻烦之后的维修单。",
            "今天的航道像是专门给我们留了个缺口，我建议趁早走。",
            "你决定目的地，我负责把风险压到还能睡得着的程度。",
        ],
        "工程员" => &[
            "这船不算体面，但还能飞。边境上很多人连这点本钱都没有。",
            "反应堆今天心情还行，但它要是再吃劣质燃料，我可不替它说话。",
            "船壳上的旧伤我都记着，哪里先裂我比谁都清楚。",
            "引擎声一旦不对，我隔两层舱壁都能听出来。",
            "这船能飞到现在，不是运气，是我拧紧了该拧紧的每颗螺栓。",
            "你要是想再压一点性能，我能做到，就是别问代价。",
            "维修清单我已经列好了，只差你点头和信用点。",
            "只要别再被海盗当靶子，我今天能让它再多撑一个航季。",
            "有人把这艘船叫破船，我一般让他先看看账单。",
        ],
        "通用船员" => &[
            "大家凑在这条船上，各有各的原因，至少现在方向还一致。",
            "船上活不少，但只要你开口，我这边就能顶上。",
            "边境站的人已经认得我们了，这算好事，至少大多数时候是。",
            "今天气氛不错，说明大家都还觉得这趟能赚。",
            "我没什么大道理，能把手头这份活干稳就行。",
            "只要分工清楚，这船看起来比实际更像一支队伍。",
            "你负责决定方向，我们负责让决定别太难看。",
            "船上事情再乱，至少饭还热着，说明局面还没坏透。",
            "活是累了点，但总比在边境站等别人施舍工作强。",
        ],
        _ => &[
            "这地方没有谁是真正中立的，我们只是暂时还没被哪边彻底吞进去。",
            "舰长，今天这船还挺有精神。",
            "边境生活不算轻松，但我们已经比很多人走得远了。",
            "你下决定的时候很快，这对一艘船来说是好事。",
            "下一趟跑哪儿，我这边都准备跟上。",
            "船还能跑，队伍还在，这就够继续往前了。",
            "只要还有下一单，我们就不算停下。",
        ],
    }
}

fn contextual_dialogue_pool<'a>(state: &'a GameState, member: &CrewMember) -> Vec<&'a str> {
    let mut lines = Vec::new();
    if state.ship.hull < state.ship.max_hull / 2 {
        lines.push("船体掉得有点狠，再硬跑下去就是拿命换时间。");
    }
    if state.player.credits < 120 {
        lines.push("账上这点钱得省着花，下一次失手就不一定补得回来了。");
    }
    if state.player.credits > 500 {
        lines.push("这阵子进账不错，终于不像是在拿最后一点积蓄赌命了。");
    }
    if state.ship.upgrade_tier >= 3 {
        lines.push("现在这船的反应比以前利索多了，很多老对手都跟不上我们的节奏。");
    }
    if super::crew_total_skill(state) >= 8 {
        lines.push("最近训练见效了，大家做事都没以前那么生涩。");
    }
    if state.active_plan.is_some() {
        lines.push("挂机计划我都看过了，只要按节奏走，下次上线不会空手。");
    }
    if state
        .missions
        .iter()
        .any(|mission| mission.status == MissionStatus::Accepted)
    {
        lines.push("手上那单还挂着呢，别让委托人等到开始怀疑我们已经跑路。");
    }
    if reputation_value(state, Faction::Federation) >= 10 {
        lines.push("联邦最近看我们的眼神比以前顺多了，至少检查的时候没那么刻薄。");
    }
    if reputation_value(state, Faction::TradeUnion) >= 10 {
        lines.push("商盟开始把我们当成能长期合作的承运人了，这比一次高价单更值钱。");
    }
    if reputation_value(state, Faction::FringeStation) >= 10 {
        lines.push("边境站的人愿意给我们留泊位，说明这条船在外环已经有点名声了。");
    }
    if reputation_value(state, Faction::BlackMarket) >= 5 {
        lines.push("黑市那边开始把我们当自己人了，这种关系值钱，但也烫手。");
    }
    if reputation_value(state, Faction::BlackMarket) <= -8 {
        lines.push("黑市的人最近对我们咬牙切齿，最好别单独走进他们的酒吧。");
    }
    if member.skill >= 5 {
        lines.push("要是接下来碰上硬仗，我这边能扛的活比以前多得多。");
    }
    if lines.is_empty() {
        lines.push("船上暂时没什么突发情况，这种平静在边境已经算奢侈品了。");
    }
    lines
}

fn reputation_value(state: &GameState, faction: Faction) -> i32 {
    state
        .reputations
        .iter()
        .find(|rep| rep.faction == faction)
        .map(|rep| rep.value)
        .unwrap_or_default()
}
