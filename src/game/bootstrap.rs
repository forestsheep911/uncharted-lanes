use ::time::OffsetDateTime;

use crate::model::{
    CrewDiscipline, CrewMember, CrewRarity, CrewStation, EventKind, Faction, FactionReputation,
    GameState, Loadout, Player, ResearchState, Ship, ShipCombatSpec,
};

pub(crate) fn new_game() -> GameState {
    let mut state = GameState {
        save_version: super::SAVE_VERSION,
        dev_mode: true,
        time_scale: 3600,
        time_offset_secs: 0,
        last_tick_at: Some(OffsetDateTime::now_utc().unix_timestamp()),
        player: Player {
            name: "临时负责人".to_string(),
            credits: 220,
            fuel: 12,
            supplies: 10,
            crew: vec![
                CrewMember {
                    name: "Lin".to_string(),
                    epithet: "航迹师".to_string(),
                    role: "领航员".to_string(),
                    skill: 2,
                    rarity: CrewRarity::Common,
                    discipline: CrewDiscipline::Navigation,
                    preferred_station: CrewStation::Navigation,
                    trait_summary: "擅长航迹修正与锁定窗口延展。".to_string(),
                    build_focus: "快攻节奏、导弹锁定、规避流".to_string(),
                    counters: "慢热重炮、依赖充能窗口的舰船".to_string(),
                    countered_by: "高精度锁定、强压制电战".to_string(),
                    weekly_pay: 6,
                    skill_ceiling: 5,
                },
                CrewMember {
                    name: "Tao".to_string(),
                    epithet: "值机扳手".to_string(),
                    role: "工程员".to_string(),
                    skill: 2,
                    rarity: CrewRarity::Common,
                    discipline: CrewDiscipline::Engineering,
                    preferred_station: CrewStation::Engineering,
                    trait_summary: "偏稳健抢修，能把船体一点点拉回来。".to_string(),
                    build_focus: "拖战续航、装甲维修、稳守流".to_string(),
                    counters: "持续消耗、低穿甲输出".to_string(),
                    countered_by: "高爆发穿甲、斩杀流".to_string(),
                    weekly_pay: 7,
                    skill_ceiling: 6,
                },
            ],
        },
        ship: Ship {
            name: "无主航道".to_string(),
            model: "Kite-class Hull 17".to_string(),
            hull: 100,
            max_hull: 100,
            cargo_capacity: 20,
            crew_capacity: 8,
            active_crew_slots: 5,
            default_sortie_crew: vec!["Lin".to_string(), "Tao".to_string()],
            firepower: 8,
            engine: 7,
            upgrade_tier: 1,
            loadout: Loadout::Balanced,
            combat: ShipCombatSpec::default(),
        },
        reputations: vec![
            FactionReputation {
                faction: Faction::Federation,
                value: -1,
            },
            FactionReputation {
                faction: Faction::TradeUnion,
                value: 4,
            },
            FactionReputation {
                faction: Faction::FringeStation,
                value: 11,
            },
            FactionReputation {
                faction: Faction::BlackMarket,
                value: -5,
            },
        ],
        missions: Vec::new(),
        active_battle: None,
        active_plan: None,
        last_exit_at: None,
        next_mission_id: 1,
        next_recruit_id: 1,
        recruits: Vec::new(),
        history: Vec::new(),
        research: ResearchState::default(),
        contracts: Vec::new(),
    };

    super::refill_missions(&mut state);
    super::crew::refill_recruits(&mut state);
    super::contracts::ensure_contracts(&mut state);
    super::push_history(
        &mut state,
        EventKind::NewGame,
        "在外环边境接手一艘登记不完整的旧船，准备靠跑活维持运转".to_string(),
        0,
        0,
        0,
        0,
        vec![],
    );
    state
}
