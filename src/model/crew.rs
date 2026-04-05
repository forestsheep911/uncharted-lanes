use serde::{Deserialize, Serialize};

use super::Faction;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrewMember {
    pub name: String,
    pub role: String,
    pub skill: i32,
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
