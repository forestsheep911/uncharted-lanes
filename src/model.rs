use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameState {
    pub save_version: u32,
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrewMember {
    pub name: String,
    pub role: String,
    pub skill: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FactionReputation {
    pub faction: Faction,
    pub value: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Faction {
    Federation,
    TradeUnion,
    FringeStation,
    BlackMarket,
}

impl Faction {
    pub fn label(self) -> &'static str {
        match self {
            Self::Federation => "联邦",
            Self::TradeUnion => "商盟",
            Self::FringeStation => "边境站",
            Self::BlackMarket => "黑市",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryEvent {
    pub timestamp: i64,
    pub kind: EventKind,
    pub summary: String,
    pub credits_delta: i32,
    pub hull_delta: i32,
    #[serde(default)]
    pub fuel_delta: i32,
    #[serde(default)]
    pub supplies_delta: i32,
    #[serde(default)]
    pub reputation_changes: Vec<ReputationChange>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReputationChange {
    pub faction: Faction,
    pub delta: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum EventKind {
    MissionCompleted,
    MissionFailed,
    OfflinePlan,
    ChallengePirate,
    ChallengeSmuggle,
    Repair,
    Upgrade,
    BuyCrew,
    BuyShip,
    BuyFuel,
    BuySupplies,
    RecruitSpecialist,
    Train,
    Research,
    ContractRefresh,
    NewGame,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ResearchState {
    #[serde(default)]
    pub propulsion: u8,
    #[serde(default)]
    pub logistics: u8,
    #[serde(default)]
    pub tactics: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FactionContract {
    pub faction: Faction,
    pub preferred_kind: MissionKind,
    pub bonus_credits: i32,
    pub bonus_reputation: i32,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecruitCandidate {
    pub id: u32,
    pub name: String,
    pub epithet: String,
    pub role: String,
    pub skill: i32,
    pub signing_cost: i32,
    pub faction_hint: Faction,
    pub bio: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Mission {
    pub id: u32,
    pub kind: MissionKind,
    pub title: String,
    pub reward: i32,
    pub risk: u8,
    pub duration_hours: u32,
    pub status: MissionStatus,
    pub faction: Faction,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MissionKind {
    Transport,
    Patrol,
    PirateHunt,
    Procurement,
}

impl MissionKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Transport => "运输",
            Self::Patrol => "巡逻",
            Self::PirateHunt => "清剿海盗",
            Self::Procurement => "采买交付",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MissionStatus {
    Available,
    Accepted,
    Completed,
    Failed,
}

impl MissionStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Available => "可接",
            Self::Accepted => "进行中",
            Self::Completed => "已完成",
            Self::Failed => "已失败",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActivePlan {
    pub kind: PlanKind,
    pub started_at: i64,
    pub duration_secs: i64,
    pub expected_risk: u8,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub enum Loadout {
    #[default]
    Balanced,
    Combat,
    Cargo,
}

impl Loadout {
    pub fn label(self) -> &'static str {
        match self {
            Self::Balanced => "均衡",
            Self::Combat => "战斗",
            Self::Cargo => "货运",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub enum PlanKind {
    Trade,
    Patrol,
    Salvage,
    Training,
}

impl PlanKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Trade => "跑商",
            Self::Patrol => "巡逻",
            Self::Salvage => "打捞",
            Self::Training => "训练",
        }
    }
}

fn default_fuel() -> i32 {
    12
}

fn default_supplies() -> i32 {
    10
}
