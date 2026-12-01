use serde::{Deserialize, Serialize};

pub const INTERVAL_MIN: u32 = 5;
pub const INTERVAL_MAX: u32 = 180;
pub const WATER_GOAL_MIN: u32 = 1;
pub const WATER_GOAL_MAX: u32 = 20;

fn default_interval() -> u32 {
    30
}

fn default_true() -> bool {
    true
}

fn default_volume() -> u32 {
    70
}

fn default_scale() -> f32 {
    1.0
}

fn default_ui_font() -> u32 {
    32
}

fn default_water_goal() -> u32 {
    8
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    #[default]
    Auto,
    Zh,
    En,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    #[serde(default = "default_interval")]
    pub interval: u32,
    #[serde(default = "default_true")]
    pub sound: bool,
    #[serde(default = "default_volume")]
    pub volume: u32,
    #[serde(default = "default_scale")]
    pub scale: f32,
    #[serde(default = "default_ui_font")]
    pub ui_font: u32,
    #[serde(default = "default_true")]
    pub water_on: bool,
    #[serde(default = "default_water_goal")]
    pub water_goal: u32,
    #[serde(default = "default_true")]
    pub show_work: bool,
    #[serde(default)]
    pub lang: Lang,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            interval: 30,
            sound: true,
            volume: 70,
            scale: 1.0,
            ui_font: 32,
            water_on: true,
            water_goal: 8,
            show_work: true,
            lang: Lang::Auto,
        }
    }
}

impl Settings {
    pub fn normalize(&mut self) {
        self.interval = self.interval.clamp(INTERVAL_MIN, INTERVAL_MAX);
        self.volume = self.volume.min(100);
        self.water_goal = self.water_goal.clamp(WATER_GOAL_MIN, WATER_GOAL_MAX);
        if !self.scale.is_finite() {
            self.scale = 1.0;
        }
        self.scale = self.scale.clamp(0.5, 3.0);
        self.ui_font = self.ui_font.clamp(12, 72);
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DayState {
    #[serde(default)]
    pub day_key: String,
    #[serde(default)]
    pub drinks: u32,
    #[serde(default)]
    pub water_ms: i64,
    #[serde(default)]
    pub worked_ms: i64,
    #[serde(default)]
    pub full_since: Option<i64>,
}

impl DayState {
    pub fn fresh(day_key: String) -> Self {
        Self {
            day_key,
            drinks: 0,
            water_ms: 0,
            worked_ms: 0,
            full_since: None,
        }
    }
}

impl Default for DayState {
    fn default() -> Self {
        Self::fresh(String::new())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeState {
    #[serde(default)]
    pub pc_on: bool,
    #[serde(default)]
    pub away: bool,
    #[serde(default)]
    pub off_work: bool,
    #[serde(default)]
    pub paused_until: Option<i64>,
    #[serde(default)]
    pub next_due_at: Option<i64>,
    #[serde(default)]
    pub mini: bool,
}

/// Bottom-right corner of the widget window, in physical screen pixels.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Pos {
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PersistedState {
    #[serde(default)]
    pub settings: Settings,
    #[serde(default)]
    pub day: DayState,
    #[serde(default)]
    pub runtime: RuntimeState,
    #[serde(default)]
    pub pos: Option<Pos>,
}
