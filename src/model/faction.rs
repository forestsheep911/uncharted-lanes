use serde::{Deserialize, Serialize};

use super::MissionKind;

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
pub struct ReputationChange {
    pub faction: Faction,
    pub delta: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FactionContract {
    pub faction: Faction,
    pub preferred_kind: MissionKind,
    pub bonus_credits: i32,
    pub bonus_reputation: i32,
    pub note: String,
}
