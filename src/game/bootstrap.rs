use ::time::OffsetDateTime;

use crate::model::{
    CrewMember, EventKind, Faction, FactionReputation, GameState, Loadout, Player, ResearchState,
    Ship,
};

pub(crate) fn new_game() -> GameState {
    let mut state = GameState {
        save_version: super::SAVE_VERSION,
        dev_mode: true,
        time_scale: 3600,
        time_offset_secs: 0,
        last_tick_at: Some(OffsetDateTime::now_utc().unix_timestamp()),
        player: Player {
            name: "新任舰长".to_string(),
            credits: 250,
            fuel: 12,
            supplies: 10,
            crew: vec![
                CrewMember {
                    name: "Lin".to_string(),
                    role: "领航员".to_string(),
                    skill: 2,
                },
                CrewMember {
                    name: "Tao".to_string(),
                    role: "工程员".to_string(),
                    skill: 2,
                },
            ],
        },
        ship: Ship {
            name: "拾荒者号".to_string(),
            model: "Kite-class".to_string(),
            hull: 100,
            max_hull: 100,
            cargo_capacity: 20,
            firepower: 8,
            engine: 7,
            upgrade_tier: 1,
            loadout: Loadout::Balanced,
        },
        reputations: vec![
            FactionReputation {
                faction: Faction::Federation,
                value: 0,
            },
            FactionReputation {
                faction: Faction::TradeUnion,
                value: 5,
            },
            FactionReputation {
                faction: Faction::FringeStation,
                value: 10,
            },
            FactionReputation {
                faction: Faction::BlackMarket,
                value: -5,
            },
        ],
        missions: Vec::new(),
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
        "创建新游戏".to_string(),
        0,
        0,
        0,
        0,
        vec![],
    );
    state
}
