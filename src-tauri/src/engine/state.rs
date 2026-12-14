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

fn default_bg_opacity() -> u32 {
    50
}

fn default_away_idle_minutes() -> u32 {
    2
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    #[default]
    Auto,
    Zh,
    En,
}

/// 悬停 × 按钮的行为：隐藏到托盘（默认，防误触退出）或直接退出程序。
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum CloseAction {
    #[default]
    Hide,
    Quit,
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
    /// Launch the widget when the user logs in. Off by default.
    #[serde(default)]
    pub auto_start: bool,
    /// 完整模式场景底板透明度 0–100，0 = 纯透明；迷你杯排不加背景。
    #[serde(default = "default_bg_opacity")]
    pub bg_opacity: u32,
    /// 智能休息检测开关：空闲超阈值自动离座。
    #[serde(default = "default_true")]
    pub smart_away: bool,
    /// 空闲离座阈值（分钟），1–10。
    #[serde(default = "default_away_idle_minutes")]
    pub away_idle_minutes: u32,
    /// 悬停 × 按钮行为：隐藏到托盘或退出程序。
    #[serde(default)]
    pub close_action: CloseAction,
    /// 全屏应用在前台时不弹卡片、不发通知、不响提示音。
    #[serde(default = "default_true")]
    pub fullscreen_dnd: bool,
    /// 工作中的随机小动作；关闭后保留必要的提醒动作。
    #[serde(default = "default_true")]
    pub idle_actions: bool,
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
            auto_start: false,
            bg_opacity: 50,
            smart_away: true,
            away_idle_minutes: 2,
            close_action: CloseAction::Hide,
            fullscreen_dnd: true,
            idle_actions: true,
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
        self.bg_opacity = self.bg_opacity.min(100);
        self.away_idle_minutes = self.away_idle_minutes.clamp(1, 10);
    }
}

/// 键鼠空闲时长和会话锁定状态；由主进程采样，测试直接注入。
#[derive(Debug, Clone, Copy)]
pub struct InputActivity {
    pub idle_ms: u32,
    pub locked: bool,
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
    /// 已确认“我站起来了”的次数，用于每日聚合。
    #[serde(default)]
    pub stand_acks: u32,
}

impl DayState {
    pub fn fresh(day_key: String) -> Self {
        Self {
            day_key,
            drinks: 0,
            water_ms: 0,
            worked_ms: 0,
            full_since: None,
            stand_acks: 0,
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
    /// 仅标记离座来源，不另设状态机；重启后仍可自动恢复。
    #[serde(default)]
    pub auto_away: bool,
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

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DayRecord {
    pub day_key: String,
    pub worked_ms: i64,
    pub drinks: u32,
    pub stand_acks: u32,
}

impl DayRecord {
    pub fn from_day(day: &DayState) -> Self {
        Self {
            day_key: day.day_key.clone(),
            worked_ms: day.worked_ms,
            drinks: day.drinks,
            stand_acks: day.stand_acks,
        }
    }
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
    /// 仅保存每天总量：在座时长、喝水杯数、站立确认次数。
    #[serde(default)]
    pub history: Vec<DayRecord>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn close_action_defaults_to_hide_and_roundtrips() {
        let settings = Settings::default();
        assert_eq!(settings.close_action, CloseAction::Hide);
        let json = serde_json::to_string(&settings).unwrap();
        assert!(json.contains("\"closeAction\":\"hide\""));
        let restored: Settings = serde_json::from_str(&json).unwrap();
        assert_eq!(restored.close_action, CloseAction::Hide);
        let quit: Settings =
            serde_json::from_str(r#"{"closeAction":"quit"}"#).unwrap();
        assert_eq!(quit.close_action, CloseAction::Quit);
        // 旧存档没有该字段时使用默认隐藏。
        let legacy: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(legacy.close_action, CloseAction::Hide);
        assert!(legacy.idle_actions);
    }

    #[test]
    fn idle_actions_default_on_and_roundtrip() {
        let settings: Settings = serde_json::from_str(r#"{"idleActions":false}"#).unwrap();
        assert!(!settings.idle_actions);
        let json = serde_json::to_string(&settings).unwrap();
        assert!(json.contains("\"idleActions\":false"));
        assert!(!serde_json::from_str::<Settings>(&json).unwrap().idle_actions);
    }

    #[test]
    fn legacy_settings_without_autostart_defaults_off() {
        let json = r#"{"interval":45,"sound":false,"volume":50,"scale":1.5,"uiFont":28,"waterOn":true,"waterGoal":6,"showWork":false,"lang":"zh"}"#;
        let settings: Settings = serde_json::from_str(json).expect("legacy settings parse");
        assert!(!settings.auto_start);
        assert_eq!(settings.bg_opacity, 50);
        assert!(settings.smart_away);
        assert_eq!(settings.away_idle_minutes, 2);
        assert_eq!(settings.interval, 45);
        assert_eq!(settings.lang, Lang::Zh);
    }

    #[test]
    fn appearance_and_idle_settings_roundtrip_and_normalize() {
        let mut settings: Settings =
            serde_json::from_str(r#"{"bgOpacity":101,"smartAway":false,"awayIdleMinutes":0}"#)
                .unwrap();
        settings.normalize();
        assert_eq!(settings.bg_opacity, 100);
        assert_eq!(settings.away_idle_minutes, 1);
        assert!(!settings.smart_away);
        settings.bg_opacity = 0;
        settings.away_idle_minutes = 99;
        settings.normalize();
        assert_eq!(settings.bg_opacity, 0);
        assert_eq!(settings.away_idle_minutes, 10);
        let json = serde_json::to_string(&settings).unwrap();
        assert!(json.contains("\"bgOpacity\":0"));
        assert!(json.contains("\"smartAway\":false"));
        assert!(json.contains("\"awayIdleMinutes\":10"));
        let restored: Settings = serde_json::from_str(&json).unwrap();
        assert_eq!(restored, settings);
    }

    #[test]
    fn autostart_serializes_camel_case_and_roundtrips() {
        let settings = Settings {
            auto_start: true,
            ..Settings::default()
        };
        let json = serde_json::to_string(&settings).expect("serialize");
        assert!(json.contains("\"autoStart\":true"));
        let back: Settings = serde_json::from_str(&json).expect("parse");
        assert!(back.auto_start);
    }
}
