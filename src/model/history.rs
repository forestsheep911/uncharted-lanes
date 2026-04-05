use serde::{Deserialize, Serialize};

use super::ReputationChange;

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
