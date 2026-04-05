use serde::{Deserialize, Serialize};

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
pub struct ActivePlan {
    pub kind: PlanKind,
    pub started_at: i64,
    #[serde(default)]
    pub last_processed_at: i64,
    #[serde(default)]
    pub total_ticks: u64,
    #[serde(default)]
    pub total_credits: i32,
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
    OddJob,
    PatchHull,
    Refuel,
    Resupply,
}

impl PlanKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Trade => "跑商",
            Self::Patrol => "巡逻",
            Self::Salvage => "打捞",
            Self::Training => "训练",
            Self::OddJob => "站内零工",
            Self::PatchHull => "应急修补",
            Self::Refuel => "回收燃料",
            Self::Resupply => "搜集补给",
        }
    }
}
