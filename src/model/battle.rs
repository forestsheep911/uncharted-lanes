use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShipSizeClass {
    Light,
    #[default]
    Medium,
    Heavy,
}

impl ShipSizeClass {
    pub fn label(self) -> &'static str {
        match self {
            Self::Light => "轻型",
            Self::Medium => "中型",
            Self::Heavy => "重型",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum WeaponType {
    Laser,
    #[default]
    Kinetic,
    Missile,
    Ion,
}

impl WeaponType {
    pub fn label(self) -> &'static str {
        match self {
            Self::Laser => "激光",
            Self::Kinetic => "动能",
            Self::Missile => "导弹",
            Self::Ion => "离子",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShipCombatSpec {
    #[serde(default)]
    pub size_class: ShipSizeClass,
    #[serde(default = "default_shield")]
    pub shield: i32,
    #[serde(default = "default_armor")]
    pub armor: i32,
    #[serde(default = "default_maneuver")]
    pub maneuver: i32,
    #[serde(default = "default_accuracy")]
    pub accuracy: i32,
    #[serde(default = "default_sensor")]
    pub sensor: i32,
    #[serde(default = "default_ecm")]
    pub ecm: i32,
    #[serde(default)]
    pub weapon_type: WeaponType,
    #[serde(default)]
    pub defense_profile: DefenseProfile,
    #[serde(default)]
    pub tactic: BattleTactic,
    #[serde(default = "default_retreat_threshold")]
    pub retreat_threshold: i32,
    #[serde(default)]
    pub crew_assignments: CrewBattleAssignments,
}

impl Default for ShipCombatSpec {
    fn default() -> Self {
        Self {
            size_class: ShipSizeClass::Medium,
            shield: default_shield(),
            armor: default_armor(),
            maneuver: default_maneuver(),
            accuracy: default_accuracy(),
            sensor: default_sensor(),
            ecm: default_ecm(),
            weapon_type: WeaponType::Kinetic,
            defense_profile: DefenseProfile::Balanced,
            tactic: BattleTactic::Balanced,
            retreat_threshold: default_retreat_threshold(),
            crew_assignments: CrewBattleAssignments::default(),
        }
    }
}

fn default_shield() -> i32 {
    8
}

fn default_armor() -> i32 {
    7
}

fn default_maneuver() -> i32 {
    7
}

fn default_accuracy() -> i32 {
    7
}

fn default_sensor() -> i32 {
    6
}

fn default_ecm() -> i32 {
    5
}

fn default_retreat_threshold() -> i32 {
    35
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum DefenseProfile {
    #[default]
    Balanced,
    Shield,
    Armor,
    Ecm,
}

impl DefenseProfile {
    pub fn label(self) -> &'static str {
        match self {
            Self::Balanced => "均衡防御",
            Self::Shield => "护盾偏置",
            Self::Armor => "装甲偏置",
            Self::Ecm => "电子规避",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum BattleTactic {
    Aggressive,
    #[default]
    Balanced,
    Defensive,
    Disruptive,
}

impl BattleTactic {
    pub fn label(self) -> &'static str {
        match self {
            Self::Aggressive => "强攻",
            Self::Balanced => "均衡",
            Self::Defensive => "稳守",
            Self::Disruptive => "压制",
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CrewBattleAssignments {
    #[serde(default)]
    pub gunnery: Option<String>,
    #[serde(default)]
    pub engineering: Option<String>,
    #[serde(default)]
    pub ewar: Option<String>,
}

#[derive(Debug, Clone)]
pub struct BattleUnit {
    pub name: String,
    pub role: String,
    pub size_class: ShipSizeClass,
    pub hull: i32,
    pub shield: i32,
    pub armor: i32,
    pub maneuver: i32,
    pub accuracy: i32,
    pub sensor: i32,
    pub ecm: i32,
    pub weapon_power: i32,
    pub weapon_type: WeaponType,
    pub cargo_capacity: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BattleKind {
    PirateSkirmish,
}

impl BattleKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::PirateSkirmish => "海盗遭遇战",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BattleAction {
    Attack,
    Guard,
    Repair,
    Retreat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EnemyIntent {
    Volley,
    Brace,
    Jam,
    Charge,
}

impl EnemyIntent {
    pub fn label(self) -> &'static str {
        match self {
            Self::Volley => "主炮齐射",
            Self::Brace => "收束防线",
            Self::Jam => "电子压制",
            Self::Charge => "强压突进",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BattleShipState {
    pub name: String,
    pub role: String,
    pub size_class: ShipSizeClass,
    #[serde(default = "default_retreat_threshold")]
    pub retreat_threshold: i32,
    pub max_hull: i32,
    pub hull: i32,
    pub max_shield: i32,
    pub shield: i32,
    pub armor: i32,
    pub maneuver: i32,
    pub accuracy: i32,
    pub sensor: i32,
    pub ecm: i32,
    pub weapon_power: i32,
    pub weapon_type: WeaponType,
    pub cargo_capacity: i32,
    #[serde(default)]
    pub weapon_charge_ticks: u32,
    #[serde(default)]
    pub fire_interval_ticks: u32,
    #[serde(default)]
    pub accuracy_buff_ticks: u32,
    #[serde(default)]
    pub damage_buff_ticks: u32,
    #[serde(default)]
    pub repair_ticks: u32,
    #[serde(default)]
    pub laser_immunity_ticks: u32,
    #[serde(default)]
    pub accuracy_debuff_ticks: u32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BattleOfficerState {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub skill: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BattleState {
    pub kind: BattleKind,
    pub turn: u32,
    pub player: BattleShipState,
    pub enemy: BattleShipState,
    pub enemy_intent: EnemyIntent,
    #[serde(default)]
    pub last_tick_ms: i64,
    #[serde(default)]
    pub gunnery_officer: BattleOfficerState,
    #[serde(default)]
    pub engineering_officer: BattleOfficerState,
    #[serde(default)]
    pub ewar_officer: BattleOfficerState,
    #[serde(default)]
    pub gunnery_cooldown_ticks: u32,
    #[serde(default)]
    pub engineering_cooldown_ticks: u32,
    #[serde(default)]
    pub ewar_cooldown_ticks: u32,
    #[serde(default)]
    pub last_player_action: Option<BattleAction>,
}
