use serde::{Deserialize, Serialize};

use super::{
    ActivePlan, CrewMember, FactionContract, FactionReputation, HistoryEvent, Loadout, Mission,
    RecruitCandidate, ResearchState,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameState {
    pub save_version: u32,
    #[serde(default = "default_dev_mode")]
    pub dev_mode: bool,
    #[serde(default = "default_time_scale")]
    pub time_scale: u32,
    #[serde(default)]
    pub time_offset_secs: i64,
    #[serde(default)]
    pub last_tick_at: Option<i64>,
    pub player: Player,
    pub ship: Ship,
    pub reputations: Vec<FactionReputation>,
    pub missions: Vec<Mission>,
    pub active_plan: Option<ActivePlan>,
    pub last_exit_at: Option<i64>,
    pub next_mission_id: u32,
    #[serde(default)]
    pub next_recruit_id: u32,
    #[serde(default)]
    pub recruits: Vec<RecruitCandidate>,
    #[serde(default)]
    pub history: Vec<HistoryEvent>,
    #[serde(default)]
    pub research: ResearchState,
    #[serde(default)]
    pub contracts: Vec<FactionContract>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Player {
    pub name: String,
    pub credits: i32,
    #[serde(default = "default_fuel")]
    pub fuel: i32,
    #[serde(default = "default_supplies")]
    pub supplies: i32,
    pub crew: Vec<CrewMember>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ship {
    pub name: String,
    pub model: String,
    pub hull: i32,
    pub max_hull: i32,
    pub cargo_capacity: i32,
    pub firepower: i32,
    pub engine: i32,
    pub upgrade_tier: u32,
    #[serde(default)]
    pub loadout: Loadout,
}

fn default_fuel() -> i32 {
    12
}

fn default_supplies() -> i32 {
    10
}

fn default_dev_mode() -> bool {
    true
}

fn default_time_scale() -> u32 {
    3600
}
