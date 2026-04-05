use serde::{Deserialize, Serialize};

use super::Faction;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Mission {
    pub id: u32,
    pub kind: MissionKind,
    pub title: String,
    pub reward: i32,
    pub risk: u8,
    pub duration_hours: u32,
    #[serde(default)]
    pub accepted_at: Option<i64>,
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
    ReadyToTurnIn,
    Completed,
    Failed,
}

impl MissionStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Available => "可接",
            Self::Accepted => "进行中",
            Self::ReadyToTurnIn => "待结算",
            Self::Completed => "已完成",
            Self::Failed => "已失败",
        }
    }
}
