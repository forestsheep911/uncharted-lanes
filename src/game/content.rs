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
            "将医疗物资送往近地轨道站",
            "为边境医院转运低温药剂",
            "护送工业零件抵达货运栈桥",
            "替商盟运送紧急补给箱",
        ],
        MissionKind::Patrol => &[
            "巡查边境航线并回报异常活动",
            "护送民用采矿艇通过碎石带",
            "检查外环中继站附近的陌生信号",
            "在贸易走廊执行短程护航",
        ],
        MissionKind::PirateHunt => &[
            "追踪并压制小股海盗",
            "清剿伏击商船的边境匪帮",
            "拦截失联航道上的海盗侦察艇",
            "围堵逃向黑市节点的武装快艇",
        ],
        MissionKind::Procurement => &[
            "替边境站采买紧缺零件",
            "为维修船坞搜集缺失的反应堆阀门",
            "给殖民前哨筹措应急燃料棒",
            "替自治站补齐断货的传感器组件",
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
        1 => "基础民用任务，需升级飞船或提高声望以解锁清剿海盗",
        2 => "已开放高风险任务与更高报酬",
        3 => "高级任务板，奖励上浮",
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
        title: "新手委托：向近地轨道站送一批常规补给".to_string(),
        reward: 76,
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
                "边境雷达发现可疑信号",
                [2, 0, -1],
                "1 追踪 2 绕行 3 伪装等待",
            ),
            (
                "海盗舰发起通讯干扰",
                [0, 2, -2],
                "1 强行突破 2 校准频段 3 保持静默",
            ),
            ("交火窗口出现", [2, 1, -3], "1 集火 2 稳扎稳打 3 赌命冲锋"),
        ],
        [
            (
                "侦察无人机锁定了一艘改装货船",
                [2, 1, -2],
                "1 贴近扫描 2 远程跟踪 3 立刻开火",
            ),
            (
                "对方释放诱饵信标试图分散火控",
                [1, 2, -2],
                "1 切手动瞄准 2 重设识别库 3 全武器齐射",
            ),
            (
                "海盗准备跳跃撤离",
                [2, 0, -3],
                "1 打引擎 2 保持压制 3 冒险登船",
            ),
        ],
        [
            (
                "一支商船队报告遭遇尾随",
                [1, 2, -1],
                "1 诱敌出洞 2 贴身护航 3 关闭识别信标",
            ),
            (
                "伏击舰从陨石阴影中冒出",
                [2, 0, -2],
                "1 提前转向 2 正面接敌 3 抛弃货柜诱敌",
            ),
            (
                "战场残骸遮蔽了传感器",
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
                "黑市联系人要求临时改道",
                [1, 2, -2],
                "1 压速潜行 2 借民航航道 3 直接冲线",
            ),
            (
                "联邦抽检窗口开启",
                [0, 2, -3],
                "1 伪造货单 2 贿赂检查官 3 强制跳跃",
            ),
            (
                "交货时对方临时压价",
                [2, 0, -2],
                "1 坚持原价 2 接受降价 3 亮明武器",
            ),
        ],
        [
            (
                "接头人改成在废弃船坞交易",
                [2, 1, -2],
                "1 按约前往 2 先派无人机侦察 3 改走公开码头",
            ),
            (
                "巡逻艇突然要求登船核验",
                [1, 2, -3],
                "1 交假舱单 2 先递封口费 3 直接加速脱离",
            ),
            (
                "买家要求拆分货物分批交付",
                [2, 0, -1],
                "1 分批走单 2 一口价甩卖 3 改找下一家",
            ),
        ],
        [
            (
                "黑市频道传来新的安检避让路线",
                [1, 2, -2],
                "1 相信情报 2 交叉验证后再走 3 无视继续前进",
            ),
            (
                "补给仓出现可疑追踪标签",
                [2, 1, -2],
                "1 立刻拆除 2 转移到诱饵箱 3 佯装不知",
            ),
            (
                "交割现场出现第三方中间商截胡",
                [2, 0, -3],
                "1 只认原买家 2 价高者得 3 举枪震慑",
            ),
        ],
    ]
}
