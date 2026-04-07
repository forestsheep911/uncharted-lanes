use serde::{Deserialize, Serialize};

use super::Faction;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum CrewRarity {
    #[default]
    Common,
    Rare,
    Epic,
    Legendary,
}

impl CrewRarity {
    pub fn label(self) -> &'static str {
        match self {
            Self::Common => "普通",
            Self::Rare => "稀有",
            Self::Epic => "史诗",
            Self::Legendary => "传奇",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum CrewDiscipline {
    Gunnery,
    Engineering,
    Ewar,
    Navigation,
    Logistics,
    #[default]
    Generalist,
}

impl CrewDiscipline {
    pub fn label(self) -> &'static str {
        match self {
            Self::Gunnery => "火控",
            Self::Engineering => "工程",
            Self::Ewar => "电战",
            Self::Navigation => "导航",
            Self::Logistics => "后勤",
            Self::Generalist => "通才",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum CrewStation {
    Gunnery,
    Engineering,
    Ewar,
    Navigation,
    Logistics,
    #[default]
    Flexible,
}

impl CrewStation {
    pub fn label(self) -> &'static str {
        match self {
            Self::Gunnery => "火控位",
            Self::Engineering => "工程位",
            Self::Ewar => "电战位",
            Self::Navigation => "导航位",
            Self::Logistics => "后勤位",
            Self::Flexible => "机动位",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrewMember {
    pub name: String,
    #[serde(default)]
    pub epithet: String,
    pub role: String,
    pub skill: i32,
    #[serde(default)]
    pub rarity: CrewRarity,
    #[serde(default)]
    pub discipline: CrewDiscipline,
    #[serde(default)]
    pub preferred_station: CrewStation,
    #[serde(default)]
    pub trait_summary: String,
    #[serde(default)]
    pub build_focus: String,
    #[serde(default)]
    pub counters: String,
    #[serde(default)]
    pub countered_by: String,
    #[serde(default = "default_weekly_pay")]
    pub weekly_pay: i32,
    #[serde(default = "default_skill_ceiling")]
    pub skill_ceiling: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecruitCandidate {
    pub id: u32,
    pub name: String,
    pub epithet: String,
    pub role: String,
    pub skill: i32,
    #[serde(default)]
    pub rarity: CrewRarity,
    #[serde(default)]
    pub discipline: CrewDiscipline,
    #[serde(default)]
    pub preferred_station: CrewStation,
    #[serde(default)]
    pub trait_summary: String,
    #[serde(default)]
    pub build_focus: String,
    #[serde(default)]
    pub counters: String,
    #[serde(default)]
    pub countered_by: String,
    #[serde(default = "default_weekly_pay")]
    pub weekly_pay: i32,
    #[serde(default = "default_skill_ceiling")]
    pub skill_ceiling: i32,
    pub signing_cost: i32,
    pub faction_hint: Faction,
    pub bio: String,
}

fn default_weekly_pay() -> i32 {
    8
}

fn default_skill_ceiling() -> i32 {
    6
}
