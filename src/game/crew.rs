use anyhow::{Result, bail};
use rand::prelude::IndexedRandom;

use crate::model::{CrewMember, EventKind, Faction, GameState, MissionStatus, RecruitCandidate};

pub fn crew_text(state: &GameState) -> String {
    let mut lines = vec!["== 船员名单 ==".to_string()];
    for member in &state.player.crew {
        lines.push(format!(
            "{} | 职位 {} | 技能 {}",
            member.name, member.role, member.skill
        ));
    }
    lines.push(format!("总技能：{}", super::crew_total_skill(state)));
    lines.join("\n")
}

pub fn recruits_text(state: &GameState) -> String {
    let mut lines = vec!["== 人才线索 ==".to_string()];
    for candidate in &state.recruits {
        lines.push(format!(
            "#{:02} {}「{}」 | 职位 {} | 技能 {} | 签约价 {} cr | 出身 {}",
            candidate.id,
            candidate.name,
            candidate.epithet,
            candidate.role,
            candidate.skill,
            candidate.signing_cost,
            candidate.faction_hint.label()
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
        role: candidate.role.clone(),
        skill: candidate.skill,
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
        "已招募 {}「{}」加入麾下，职位 {}，技能 {}。",
        candidate.name, candidate.epithet, candidate.role, candidate.skill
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
            "== 船员通信 ==\n可对话对象：{}\n输入 `talk <名字>` 单独交谈，或输入 `talk all` 听全员反馈。",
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
        "== 拜访记录 ==\n{}「{}」\n职位：{}\n技能：{}\n签约价：{} cr\n熟悉势力：{}\n背景：{}",
        candidate.name,
        candidate.epithet,
        candidate.role,
        candidate.skill,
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
            140,
            Faction::Federation,
            "曾在联邦边境护航队服役，擅长在混战里找准最值钱的目标。",
        ),
        (
            "Mara",
            "静潮",
            "走私联络员",
            4,
            135,
            Faction::BlackMarket,
            "常年在黑市航道做接头人，知道哪些检查站只是看起来很认真。",
        ),
        (
            "Rho",
            "旧码头医生",
            "舰医",
            3,
            110,
            Faction::FringeStation,
            "在边境站给矿工和佣兵缝过太多伤口，习惯了恶劣环境。",
        ),
        (
            "Ives",
            "账本",
            "货运管事",
            3,
            105,
            Faction::TradeUnion,
            "以前替商盟跑中转账册，最擅长把一船货塞得刚刚好。",
        ),
        (
            "Sera",
            "回声",
            "传感分析员",
            5,
            175,
            Faction::Federation,
            "对信号噪声极其敏感，能从杂波里揪出真正危险的目标。",
        ),
        (
            "Venn",
            "热焊",
            "推进工程师",
            4,
            150,
            Faction::FringeStation,
            "在报废船坞里长大，对老旧引擎的脾气比对人还熟。",
        ),
        (
            "Nox",
            "三号门",
            "黑市谈判手",
            5,
            180,
            Faction::BlackMarket,
            "在最难缠的买家之间活下来的人，通常都懂什么时候该沉默。",
        ),
        (
            "Tallis",
            "顺风耳",
            "航务协调员",
            4,
            145,
            Faction::TradeUnion,
            "认识不少港区调度员，善于替船队抢到更顺手的离港窗口。",
        ),
    ];
    let (name, epithet, role, skill, signing_cost, faction_hint, bio) =
        candidates.choose(&mut rng).expect("recruit choices");

    RecruitCandidate {
        id,
        name: (*name).to_string(),
        epithet: (*epithet).to_string(),
        role: (*role).to_string(),
        skill: *skill,
        signing_cost: *signing_cost,
        faction_hint: *faction_hint,
        bio: (*bio).to_string(),
    }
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
