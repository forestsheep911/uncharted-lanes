use anyhow::{Result, bail};
use rand::Rng;
use rand::prelude::IndexedRandom;

use crate::model::{Faction, GameState, Mission, MissionKind, MissionStatus, PlanKind};

pub(crate) type ChallengeScene = (&'static str, [i32; 3], &'static str);

pub(crate) fn generate_mission(id: u32, board_tier: u32) -> Mission {
    let mut rng = rand::rng();
    let kinds = mission_kinds_for_tier(board_tier);
    let kind = *kinds.choose(&mut rng).expect("mission kind choices");
    generate_mission_by_kind(id, kind, board_tier)
}

pub(crate) fn generate_mission_board(start_id: u32, board_tier: u32) -> Vec<Mission> {
    let mut board = Vec::new();
    for (offset, kind) in mission_kinds_for_tier(board_tier).iter().enumerate() {
        board.push(generate_mission_by_kind(
            start_id + offset as u32,
            *kind,
            board_tier,
        ));
    }
    board
}

pub(crate) fn generate_mission_by_kind(id: u32, kind: MissionKind, board_tier: u32) -> Mission {
    let mut rng = rand::rng();
    let reward_bonus = (board_tier.saturating_sub(1) as i32) * 12;
    let (title, reward, risk, hours, faction) = match kind {
        MissionKind::Transport => (
            mission_title(kind, &mut rng),
            rng.random_range(72..=98) + reward_bonus,
            2,
            2,
            Faction::TradeUnion,
        ),
        MissionKind::Patrol => (
            mission_title(kind, &mut rng),
            rng.random_range(82..=118) + reward_bonus,
            3,
            3,
            Faction::Federation,
        ),
        MissionKind::PirateHunt => (
            mission_title(kind, &mut rng),
            rng.random_range(122..=166) + reward_bonus,
            5,
            4,
            Faction::Federation,
        ),
        MissionKind::Procurement => (
            mission_title(kind, &mut rng),
            rng.random_range(84..=124) + reward_bonus,
            3,
            3,
            Faction::FringeStation,
        ),
    };

    Mission {
        id,
        kind,
        title,
        reward,
        risk,
        duration_hours: hours,
        accepted_at: None,
        status: MissionStatus::Available,
        faction,
    }
}

pub(crate) fn parse_plan_kind(kind: &str) -> Result<PlanKind> {
    match kind {
        "trade" => Ok(PlanKind::Trade),
        "patrol" => Ok(PlanKind::Patrol),
        "salvage" => Ok(PlanKind::Salvage),
        "training" => Ok(PlanKind::Training),
        "oddjob" => Ok(PlanKind::OddJob),
        "patch" => Ok(PlanKind::PatchHull),
        "refuel" => Ok(PlanKind::Refuel),
        "resupply" => Ok(PlanKind::Resupply),
        _ => bail!(
            "挂机类型只支持 trade / patrol / salvage / training / oddjob / patch / refuel / resupply"
        ),
    }
}

fn mission_title(kind: MissionKind, rng: &mut impl Rng) -> String {
    let titles: &[&str] = match kind {
        MissionKind::Transport => &[
            "替外环诊疗站送一批延时药剂",
            "把欠着停泊费的货箱转运到三号栈桥",
            "替商盟分流一船不想过明账的补给",
            "将边境站急缺的净水芯送往碎石带前哨",
            "帮一支小船队捎带冷链样本穿过拥堵航道",
        ],
        MissionKind::Patrol => &[
            "巡看外环航道，确认最近失联信标的下落",
            "替边境站护送一批民用采矿艇穿过碎石带",
            "检查中继浮标附近反复出现的陌生应答",
            "在灰带贸易走廊执行一段短程护航",
            "沿废弃补给线巡查，确认有没有武装尾随",
        ],
        MissionKind::PirateHunt => &[
            "追踪最近在外环收过路费的小股海盗",
            "清掉埋伏商船的碎石带匪帮",
            "拦截失联航道上的海盗侦察艇",
            "围堵试图逃向黑市接驳点的武装快艇",
            "替一支不敢报官的小船队找回被劫走的货",
        ],
        MissionKind::Procurement => &[
            "替边境站采买一批断货的传感器组件",
            "为旧船坞搜集缺失的反应堆阀门",
            "给殖民前哨筹措一箱应急燃料棒",
            "替外环维修铺补齐老型号姿控喷嘴",
            "为站内食堂找一批能压住价格的耐储补给",
        ],
    };

    titles
        .choose(rng)
        .expect("mission title choices")
        .to_string()
}

pub(crate) fn mission_kinds_for_tier(board_tier: u32) -> &'static [MissionKind] {
    match board_tier {
        1 => &[
            MissionKind::Transport,
            MissionKind::Patrol,
            MissionKind::Procurement,
        ],
        2 | 3 => &[
            MissionKind::Transport,
            MissionKind::Patrol,
            MissionKind::Procurement,
            MissionKind::PirateHunt,
        ],
        _ => &[
            MissionKind::Transport,
            MissionKind::Patrol,
            MissionKind::Procurement,
        ],
    }
}

pub(crate) fn board_unlock_hint(state: &GameState) -> &'static str {
    match super::mission_board_tier(state) {
        1 => "目前多是边境杂活，需升级飞船或提高声望以接更危险的单子",
        2 => "已开放高风险委托，开始有人把更难啃的活交给你",
        3 => "高级任务板，说明你在这片航道已经混出了名声",
        _ => "基础任务",
    }
}

pub(crate) fn should_offer_starter_mission(state: &GameState) -> bool {
    !super::has_finished_any_mission(state)
}

pub(crate) fn starter_mission(id: u32) -> Mission {
    Mission {
        id,
        kind: MissionKind::Transport,
        title: "起步委托：替边境站把一批常规补给送到外环泊位".to_string(),
        reward: 72,
        risk: 1,
        duration_hours: 2,
        accepted_at: None,
        status: MissionStatus::Available,
        faction: Faction::TradeUnion,
    }
}

pub(crate) fn pirate_challenge_variants() -> &'static [[ChallengeScene; 3]] {
    &[
        [
            (
                "外环值班雷达捕捉到一串刻意压低的应答",
                [2, 0, -1],
                "1 追踪 2 绕行 3 伪装等待",
            ),
            (
                "对方先发来干扰脉冲，像是在试探你的火控反应",
                [0, 2, -2],
                "1 强行突破 2 校准频段 3 保持静默",
            ),
            ("短促交火窗口出现", [2, 1, -3], "1 集火 2 稳扎稳打 3 赌命冲锋"),
        ],
        [
            (
                "侦察无人机锁定了一艘编号被刮掉的改装货船",
                [2, 1, -2],
                "1 贴近扫描 2 远程跟踪 3 立刻开火",
            ),
            (
                "对方抛出诱饵信标，试图让你错过真正的引擎热源",
                [1, 2, -2],
                "1 切手动瞄准 2 重设识别库 3 全武器齐射",
            ),
            (
                "那艘船开始预热跳跃，显然不想把事拖长",
                [2, 0, -3],
                "1 打引擎 2 保持压制 3 冒险登船",
            ),
        ],
        [
            (
                "一支没挂商盟旗号的船队报告遭遇尾随",
                [1, 2, -1],
                "1 诱敌出洞 2 贴身护航 3 关闭识别信标",
            ),
            (
                "伏击舰从陨石阴影里突然露头，像是早就踩好点",
                [2, 0, -2],
                "1 提前转向 2 正面接敌 3 抛弃货柜诱敌",
            ),
            (
                "残骸云遮住了传感器，一切都只剩断断续续的回波",
                [1, 2, -3],
                "1 开探照阵列 2 拉远距离 3 盲射推进",
            ),
        ],
    ]
}

pub(crate) fn smuggle_challenge_variants() -> &'static [[ChallengeScene; 3]] {
    &[
        [
            (
                "黑市联系人临时改口，让你把货改送到更偏的接驳点",
                [1, 2, -2],
                "1 压速潜行 2 借民航航道 3 直接冲线",
            ),
            (
                "联邦抽检窗口突然提前开启，港口广播开始逐船点名",
                [0, 2, -3],
                "1 伪造货单 2 贿赂检查官 3 强制跳跃",
            ),
            (
                "接货的人见你顺利到了，立刻开始临场压价",
                [2, 0, -2],
                "1 坚持原价 2 接受降价 3 亮明武器",
            ),
        ],
        [
            (
                "接头人把交易地点改成一座半废弃船坞",
                [2, 1, -2],
                "1 按约前往 2 先派无人机侦察 3 改走公开码头",
            ),
            (
                "巡逻艇突然贴上来，要求登船核验货舱",
                [1, 2, -3],
                "1 交假舱单 2 先递封口费 3 直接加速脱离",
            ),
            (
                "买家要求拆分货物，想把风险全转嫁到你头上",
                [2, 0, -1],
                "1 分批走单 2 一口价甩卖 3 改找下一家",
            ),
        ],
        [
            (
                "黑市频道传来一条新的安检避让路线，但来源不干净",
                [1, 2, -2],
                "1 相信情报 2 交叉验证后再走 3 无视继续前进",
            ),
            (
                "补给仓里发现了一个像是被故意贴上的追踪标签",
                [2, 1, -2],
                "1 立刻拆除 2 转移到诱饵箱 3 佯装不知",
            ),
            (
                "交割现场突然冒出第三方中间商，想当场截胡",
                [2, 0, -3],
                "1 只认原买家 2 价高者得 3 举枪震慑",
            ),
        ],
    ]
}
