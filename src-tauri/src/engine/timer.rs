use chrono::{Datelike, Local, TimeZone};

use super::state::{DayState, PersistedState, Settings};

pub const SEGMENT_LIMIT_MS: i64 = 120_000;
pub const CUP_MS: i64 = 60 * 60 * 1000;
pub const REMIND_ACK_WINDOW_MS: i64 = 60_000;
pub const REMIND_RETRY_DELAY_MS: i64 = 600_000;
pub const CUP_RETRY_DELAY_MS: i64 = 600_000;
pub const SNOOZE_MS: i64 = 5 * 60_000;
pub const MISSED_QUIET_MS: i64 = 5 * 60_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    Remind,
    RetryRemind,
    ReminderHide,
    CupFull,
    CupRetry,
}

impl Event {
    pub fn name(self) -> &'static str {
        match self {
            Event::Remind => "Remind",
            Event::RetryRemind => "RetryRemind",
            Event::ReminderHide => "ReminderHide",
            Event::CupFull => "CupFull",
            Event::CupRetry => "CupRetry",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    Idle,
    Shown { shown_at: i64 },
    WaitingRetry { retry_at: i64 },
    RetryShown { shown_at: i64 },
}

pub fn now_ms() -> i64 {
    Local::now().timestamp_millis()
}

pub fn day_key(now: i64) -> String {
    match Local.timestamp_millis_opt(now).single() {
        Some(dt) => format!("{}-{}-{}", dt.year(), dt.month(), dt.day()),
        None => String::new(),
    }
}

fn end_of_day(now: i64) -> Option<i64> {
    let dt = Local.timestamp_millis_opt(now).single()?;
    let tomorrow = dt.date_naive().succ_opt()?;
    let midnight = tomorrow.and_hms_opt(0, 0, 0)?;
    Local
        .from_local_datetime(&midnight)
        .earliest()
        .map(|local| local.timestamp_millis())
}

pub struct Timer {
    state: PersistedState,
    phase: Phase,
    cup_retried: bool,
    last_tick: Option<i64>,
}

impl Timer {
    pub fn new(mut state: PersistedState, now: i64) -> Self {
        state.settings.normalize();
        let mut timer = Self {
            state,
            phase: Phase::Idle,
            cup_retried: false,
            last_tick: None,
        };
        timer.ensure_day(now);
        timer
    }

    pub fn snapshot(&self) -> PersistedState {
        self.state.clone()
    }

    pub fn settings(&self) -> &Settings {
        &self.state.settings
    }

    fn interval_ms(&self) -> i64 {
        i64::from(self.state.settings.interval) * 60_000
    }

    fn ensure_day(&mut self, now: i64) -> bool {
        let key = day_key(now);
        if self.state.day.day_key == key {
            return false;
        }
        self.state.day = DayState::fresh(key);
        self.state.runtime.pc_on = false;
        self.state.runtime.away = false;
        self.state.runtime.off_work = false;
        self.state.runtime.paused_until = None;
        self.state.runtime.next_due_at = None;
        self.phase = Phase::Idle;
        self.cup_retried = false;
        true
    }

    fn reminder_active(&self, now: i64) -> bool {
        let rt = &self.state.runtime;
        if !rt.pc_on || rt.away || rt.off_work {
            return false;
        }
        match rt.paused_until {
            Some(until) => now >= until,
            None => true,
        }
    }

    pub fn tick(&mut self, now: i64) -> Vec<Event> {
        let mut events = Vec::new();
        if self.ensure_day(now) {
            self.last_tick = None;
            return events;
        }

        if let Some(prev) = self.last_tick {
            let dt = now - prev;
            if dt > 0
                && dt < SEGMENT_LIMIT_MS
                && self.state.runtime.pc_on
                && !self.state.runtime.away
            {
                self.state.day.worked_ms += dt;
                if self.state.settings.water_on && !self.state.runtime.off_work {
                    self.state.day.water_ms += dt;
                }
            }
        }
        self.last_tick = Some(now);

        self.check_cup(now, &mut events);
        self.advance_reminder(now, &mut events);
        events
    }

    fn check_cup(&mut self, now: i64, events: &mut Vec<Event>) {
        if !self.state.settings.water_on {
            return;
        }
        if self.state.day.full_since.is_none() && self.state.day.water_ms >= CUP_MS {
            self.state.day.full_since = Some(now);
            self.cup_retried = false;
            events.push(Event::CupFull);
            return;
        }
        if let Some(since) = self.state.day.full_since {
            if !self.cup_retried && now - since >= CUP_RETRY_DELAY_MS {
                self.cup_retried = true;
                events.push(Event::CupRetry);
            }
        }
    }

    fn advance_reminder(&mut self, now: i64, events: &mut Vec<Event>) {
        if !self.reminder_active(now) {
            if self.phase != Phase::Idle {
                self.phase = Phase::Idle;
                events.push(Event::ReminderHide);
            }
            return;
        }

        for _ in 0..8 {
            let interval = self.interval_ms();
            match self.phase {
                Phase::Idle => {
                    let Some(due) = self.state.runtime.next_due_at else {
                        break;
                    };
                    if now < due {
                        break;
                    }
                    if now - due > MISSED_QUIET_MS {
                        self.state.runtime.next_due_at = Some(now + interval);
                        break;
                    }
                    self.phase = Phase::Shown { shown_at: now };
                    events.push(Event::Remind);
                }
                Phase::Shown { shown_at } => {
                    if now - shown_at < REMIND_ACK_WINDOW_MS {
                        break;
                    }
                    self.phase = Phase::WaitingRetry {
                        retry_at: shown_at + REMIND_ACK_WINDOW_MS + REMIND_RETRY_DELAY_MS,
                    };
                    self.state.runtime.next_due_at = None;
                    events.push(Event::ReminderHide);
                }
                Phase::WaitingRetry { retry_at } => {
                    if now < retry_at {
                        break;
                    }
                    self.phase = Phase::RetryShown { shown_at: retry_at };
                    events.push(Event::RetryRemind);
                }
                Phase::RetryShown { shown_at } => {
                    if now - shown_at < REMIND_ACK_WINDOW_MS {
                        break;
                    }
                    self.phase = Phase::Idle;
                    events.push(Event::ReminderHide);
                    self.state.runtime.next_due_at = Some(now + interval);
                }
            }
        }
    }

    pub fn power(&mut self, on: bool, now: i64) -> Vec<Event> {
        self.ensure_day(now);
        let mut events = Vec::new();
        let interval = self.interval_ms();
        if on {
            if !self.state.runtime.pc_on {
                self.state.day.drinks = 0;
                self.state.day.water_ms = 0;
                self.state.day.worked_ms = 0;
                self.state.day.full_since = None;
                self.cup_retried = false;
            }
            let rt = &mut self.state.runtime;
            rt.pc_on = true;
            rt.away = false;
            rt.off_work = false;
            rt.paused_until = None;
            rt.next_due_at = Some(now + interval);
            self.phase = Phase::Idle;
            self.last_tick = Some(now);
        } else {
            if self.phase != Phase::Idle {
                events.push(Event::ReminderHide);
            }
            let rt = &mut self.state.runtime;
            rt.pc_on = false;
            rt.away = false;
            rt.off_work = true;
            rt.next_due_at = None;
            self.phase = Phase::Idle;
            self.last_tick = Some(now);
        }
        events
    }

    pub fn set_away(&mut self, away: bool, now: i64) -> Vec<Event> {
        self.ensure_day(now);
        let mut events = Vec::new();
        let interval = self.interval_ms();
        if away {
            if self.phase != Phase::Idle {
                events.push(Event::ReminderHide);
            }
            self.phase = Phase::Idle;
            self.state.runtime.away = true;
            self.state.runtime.next_due_at = None;
        } else {
            self.state.runtime.away = false;
            if self.state.runtime.pc_on && !self.state.runtime.off_work {
                self.state.runtime.next_due_at = Some(now + interval);
                self.phase = Phase::Idle;
            }
        }
        self.last_tick = Some(now);
        events
    }

    pub fn drink(&mut self, now: i64) -> Vec<Event> {
        self.ensure_day(now);
        self.state.day.drinks += 1;
        self.state.day.water_ms = 0;
        self.state.day.full_since = None;
        self.cup_retried = false;
        Vec::new()
    }

    pub fn drink_to(&mut self, cup: u32, now: i64) -> Vec<Event> {
        self.ensure_day(now);
        let goal = self.state.settings.water_goal;
        let target = cup.clamp(1, goal);
        if target > self.state.day.drinks {
            self.state.day.drinks = target;
            self.state.day.water_ms = 0;
            self.state.day.full_since = None;
            self.cup_retried = false;
        }
        Vec::new()
    }

    pub fn ack(&mut self, now: i64) -> Vec<Event> {
        self.ensure_day(now);
        let mut events = Vec::new();
        if self.phase != Phase::Idle {
            events.push(Event::ReminderHide);
        }
        self.phase = Phase::Idle;
        if self.reminder_active(now) {
            self.state.runtime.next_due_at = Some(now + self.interval_ms());
        }
        events
    }

    pub fn snooze(&mut self, now: i64) -> Vec<Event> {
        self.ensure_day(now);
        let mut events = Vec::new();
        if self.phase != Phase::Idle {
            events.push(Event::ReminderHide);
        }
        self.phase = Phase::Idle;
        self.state.runtime.next_due_at = Some(now + SNOOZE_MS);
        events
    }

    pub fn pause_today(&mut self, now: i64) -> Vec<Event> {
        self.ensure_day(now);
        let mut events = Vec::new();
        if self.phase != Phase::Idle {
            events.push(Event::ReminderHide);
        }
        self.phase = Phase::Idle;
        self.state.runtime.paused_until = end_of_day(now).or(Some(now + 86_400_000));
        self.state.runtime.next_due_at = None;
        events
    }

    pub fn resume(&mut self, now: i64) -> Vec<Event> {
        self.ensure_day(now);
        self.state.runtime.paused_until = None;
        if self.reminder_active(now) {
            self.phase = Phase::Idle;
            self.state.runtime.next_due_at = Some(now + self.interval_ms());
        }
        Vec::new()
    }

    pub fn update_settings(&mut self, mut settings: Settings, now: i64) -> Vec<Event> {
        self.ensure_day(now);
        let old_interval = self.state.settings.interval;
        settings.normalize();
        self.state.settings = settings;
        if !self.state.settings.water_on {
            self.state.runtime.mini = false;
        }
        if self.state.settings.interval != old_interval
            && self.reminder_active(now)
            && self.phase == Phase::Idle
        {
            self.state.runtime.next_due_at = Some(now + self.interval_ms());
        }
        Vec::new()
    }

    pub fn set_mini(&mut self, mini: bool) {
        self.state.runtime.mini = mini;
    }

    pub fn set_pos(&mut self, pos: super::state::Pos) {
        self.state.pos = Some(pos);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::state::Settings;

    fn at(day: u32, hour: u32, minute: u32) -> i64 {
        Local
            .with_ymd_and_hms(2026, 3, day, hour, minute, 0)
            .earliest()
            .expect("valid local datetime")
            .timestamp_millis()
    }

    fn powered(now: i64, settings: Settings) -> Timer {
        let mut timer = Timer::new(PersistedState::default(), now);
        timer.update_settings(settings, now);
        timer.power(true, now);
        timer
    }

    #[test]
    fn accumulates_work_and_water_only_while_active() {
        let t0 = at(10, 9, 0);
        let mut timer = powered(t0, Settings::default());
        timer.tick(t0 + 30_000);
        let snapshot = timer.snapshot();
        assert_eq!(snapshot.day.worked_ms, 30_000);
        assert_eq!(snapshot.day.water_ms, 30_000);

        timer.set_away(true, t0 + 30_000);
        timer.tick(t0 + 90_000);
        let snapshot = timer.snapshot();
        assert_eq!(snapshot.day.worked_ms, 30_000);
        assert_eq!(snapshot.day.water_ms, 30_000);

        timer.set_away(false, t0 + 90_000);
        timer.tick(t0 + 120_000);
        let snapshot = timer.snapshot();
        assert_eq!(snapshot.day.worked_ms, 60_000);
        assert_eq!(snapshot.day.water_ms, 60_000);
    }

    #[test]
    fn ignores_segments_outside_valid_window() {
        let t0 = at(10, 9, 0);
        let mut timer = powered(t0, Settings::default());
        timer.tick(t0);
        timer.tick(t0 - 5_000);
        timer.tick(t0 + 120_000);
        timer.tick(t0 + 239_999);
        let snapshot = timer.snapshot();
        assert_eq!(snapshot.day.worked_ms, 119_999);
        assert_eq!(snapshot.day.water_ms, 119_999);
    }

    #[test]
    fn water_can_be_disabled_independently() {
        let t0 = at(10, 9, 0);
        let settings = Settings {
            water_on: false,
            ..Settings::default()
        };
        let mut timer = powered(t0, settings);
        timer.tick(t0 + 60_000);
        let snapshot = timer.snapshot();
        assert_eq!(snapshot.day.worked_ms, 60_000);
        assert_eq!(snapshot.day.water_ms, 0);
    }

    #[test]
    fn remind_fires_when_due_even_with_accumulated_ticks() {
        let t0 = at(10, 9, 0);
        let mut timer = powered(t0, Settings::default());
        let due = t0 + 30 * 60_000;
        let _ = timer.tick(due - 119_000);
        assert_eq!(timer.tick(due), vec![Event::Remind]);
    }

    #[test]
    fn unacked_reminder_hides_then_retries_then_next_round() {
        let t0 = at(10, 9, 0);
        let mut timer = powered(t0, Settings::default());
        let due = t0 + 30 * 60_000;
        assert_eq!(timer.tick(due), vec![Event::Remind]);

        let hide_at = due + REMIND_ACK_WINDOW_MS;
        assert_eq!(timer.tick(hide_at), vec![Event::ReminderHide]);
        assert_eq!(timer.snapshot().runtime.next_due_at, None);

        let retry_at = hide_at + REMIND_RETRY_DELAY_MS;
        assert_eq!(timer.tick(retry_at), vec![Event::RetryRemind]);

        let retry_hide = retry_at + REMIND_ACK_WINDOW_MS;
        assert_eq!(timer.tick(retry_hide), vec![Event::ReminderHide]);
        let next_due = retry_hide + 30 * 60_000;
        assert_eq!(timer.snapshot().runtime.next_due_at, Some(next_due));

        assert_eq!(timer.tick(next_due), vec![Event::Remind]);
    }

    #[test]
    fn ack_restarts_interval() {
        let t0 = at(10, 9, 0);
        let mut timer = powered(t0, Settings::default());
        let due = t0 + 30 * 60_000;
        timer.tick(due);
        let ack_time = due + 10_000;
        assert_eq!(timer.ack(ack_time), vec![Event::ReminderHide]);
        assert_eq!(
            timer.snapshot().runtime.next_due_at,
            Some(ack_time + 30 * 60_000)
        );
        assert!(timer.tick(ack_time + 30 * 60_000 - 1_000).is_empty());
        assert_eq!(timer.tick(ack_time + 30 * 60_000), vec![Event::Remind]);
    }

    #[test]
    fn snooze_delays_five_minutes() {
        let t0 = at(10, 9, 0);
        let mut timer = powered(t0, Settings::default());
        let due = t0 + 30 * 60_000;
        timer.tick(due);
        let snoozed_at = due + 5_000;
        assert_eq!(timer.snooze(snoozed_at), vec![Event::ReminderHide]);
        let resume_at = snoozed_at + SNOOZE_MS;
        assert_eq!(timer.snapshot().runtime.next_due_at, Some(resume_at));
        assert!(timer.tick(resume_at - 1_000).is_empty());
        assert_eq!(timer.tick(resume_at), vec![Event::Remind]);
    }

    #[test]
    fn pause_today_suppresses_reminders_but_keeps_counters() {
        let t0 = at(10, 9, 0);
        let mut timer = powered(t0, Settings::default());
        timer.tick(t0 + 60_000);
        timer.pause_today(t0 + 60_000);
        let paused = timer.snapshot().runtime.paused_until.expect("paused");
        assert!(paused > t0 + 10 * 3_600_000, "pause should last until midnight");

        timer.tick(t0 + 120_000);
        assert_eq!(timer.snapshot().day.worked_ms, 120_000);

        let due = t0 + 30 * 60_000;
        assert!(timer.tick(due).is_empty(), "paused must not remind");

        timer.resume(due + 1_000);
        assert_eq!(timer.snapshot().runtime.paused_until, None);
        assert_eq!(
            timer.snapshot().runtime.next_due_at,
            Some(due + 1_000 + 30 * 60_000)
        );
    }

    #[test]
    fn missed_reminder_beyond_five_minutes_is_quietly_rescheduled() {
        let t0 = at(10, 9, 0);
        let mut timer = powered(t0, Settings::default());
        let due = t0 + 30 * 60_000;
        let late = due + MISSED_QUIET_MS + 1;
        assert!(timer.tick(late).is_empty());
        assert_eq!(timer.snapshot().runtime.next_due_at, Some(late + 30 * 60_000));
    }

    #[test]
    fn reminder_exactly_five_minutes_late_still_fires() {
        let t0 = at(10, 9, 0);
        let mut timer = powered(t0, Settings::default());
        let due = t0 + 30 * 60_000;
        assert_eq!(timer.tick(due + MISSED_QUIET_MS), vec![Event::Remind]);
    }

    #[test]
    fn cup_full_fires_once_then_retries_once() {
        let t0 = at(10, 9, 0);
        let settings = Settings {
            interval: 180,
            ..Settings::default()
        };
        let mut timer = powered(t0, settings);

        let mut cup_event_at = None;
        for i in 1..=60 {
            let events = timer.tick(t0 + i * 60_000);
            if events.contains(&Event::CupFull) {
                cup_event_at = Some(t0 + i * 60_000);
            }
        }
        let full_at = cup_event_at.expect("cup full event");
        assert_eq!(timer.snapshot().day.water_ms, CUP_MS);
        assert_eq!(timer.snapshot().day.full_since, Some(full_at));

        assert_eq!(
            timer.tick(full_at + CUP_RETRY_DELAY_MS),
            vec![Event::CupRetry]
        );
        assert!(timer
            .tick(full_at + CUP_RETRY_DELAY_MS + 60_000)
            .is_empty());
    }

    #[test]
    fn drink_resets_water_progress() {
        let t0 = at(10, 9, 0);
        let mut timer = powered(t0, Settings::default());
        timer.tick(t0 + 60_000);
        timer.tick(t0 + 120_000);
        assert!(timer.snapshot().day.water_ms > 0);
        timer.drink(t0 + 120_000);
        let snapshot = timer.snapshot();
        assert_eq!(snapshot.day.drinks, 1);
        assert_eq!(snapshot.day.water_ms, 0);
        assert_eq!(snapshot.day.full_since, None);
        assert_eq!(snapshot.day.worked_ms, 120_000);
    }

    #[test]
    fn drink_to_marks_unrecorded_cups_and_clamps_to_goal() {
        let t0 = at(10, 9, 0);
        let mut timer = powered(t0, Settings::default());
        timer.drink_to(3, t0);
        assert_eq!(timer.snapshot().day.drinks, 3);
        timer.drink_to(2, t0);
        assert_eq!(timer.snapshot().day.drinks, 3);
        timer.drink_to(99, t0);
        assert_eq!(timer.snapshot().day.drinks, 8);
    }

    #[test]
    fn day_rollover_clears_progress_and_powers_off() {
        let t0 = at(10, 23, 50);
        let mut timer = powered(t0, Settings::default());
        timer.tick(t0 + 60_000);
        assert!(timer.snapshot().day.worked_ms > 0);

        let next_day = at(11, 0, 0) + 30_000;
        let events = timer.tick(next_day);
        assert!(events.is_empty());
        let snapshot = timer.snapshot();
        assert_eq!(snapshot.day.day_key, "2026-3-11");
        assert_eq!(snapshot.day.worked_ms, 0);
        assert_eq!(snapshot.day.water_ms, 0);
        assert_eq!(snapshot.day.drinks, 0);
        assert!(!snapshot.runtime.pc_on);
    }

    #[test]
    fn power_off_keeps_totals_and_same_day_power_on_clears_them() {
        let t0 = at(10, 9, 0);
        let mut timer = powered(t0, Settings::default());
        timer.tick(t0 + 60_000);
        let worked = timer.snapshot().day.worked_ms;
        assert_eq!(worked, 60_000);

        timer.power(false, t0 + 60_000);
        let snapshot = timer.snapshot();
        assert_eq!(snapshot.day.worked_ms, worked);
        assert!(snapshot.runtime.off_work);
        timer.tick(t0 + 180_000);
        assert_eq!(timer.snapshot().day.worked_ms, worked);

        timer.power(true, t0 + 240_000);
        let snapshot = timer.snapshot();
        assert_eq!(snapshot.day.worked_ms, 0);
        assert_eq!(snapshot.day.water_ms, 0);
        assert_eq!(snapshot.day.drinks, 0);
        assert!(snapshot.runtime.pc_on);
        assert!(!snapshot.runtime.off_work);
        assert_eq!(snapshot.runtime.next_due_at, Some(t0 + 240_000 + 30 * 60_000));
    }

    #[test]
    fn away_pauses_counters_and_reminders_then_back_reschedules() {
        let t0 = at(10, 9, 0);
        let mut timer = powered(t0, Settings::default());
        let due = t0 + 30 * 60_000;
        timer.set_away(true, t0 + 60_000);
        assert_eq!(timer.snapshot().runtime.next_due_at, None);
        assert!(timer.tick(due).is_empty());

        let back_at = due + 1_000;
        timer.set_away(false, back_at);
        assert_eq!(timer.snapshot().runtime.next_due_at, Some(back_at + 30 * 60_000));
        assert_eq!(timer.tick(back_at + 30 * 60_000), vec![Event::Remind]);
    }

    #[test]
    fn interval_change_reschedules_while_idle() {
        let t0 = at(10, 9, 0);
        let mut timer = powered(t0, Settings::default());
        let settings = Settings {
            interval: 60,
            ..Settings::default()
        };
        timer.update_settings(settings, t0 + 60_000);
        assert_eq!(
            timer.snapshot().runtime.next_due_at,
            Some(t0 + 60_000 + 60 * 60_000)
        );
        assert_eq!(timer.snapshot().settings.interval, 60);
    }

    #[test]
    fn settings_are_clamped_on_update() {        let t0 = at(10, 9, 0);
        let mut timer = powered(t0, Settings::default());
        let settings = Settings {
            interval: 1,
            water_goal: 40,
            volume: 101,
            ..Settings::default()
        };
        timer.update_settings(settings, t0);
        let snapshot = timer.snapshot();
        assert_eq!(snapshot.settings.interval, 5);
        assert_eq!(snapshot.settings.water_goal, 20);
        assert_eq!(snapshot.settings.volume, 100);
    }

    #[test]
    fn day_key_uses_local_natural_day() {
        let t0 = at(10, 9, 0);
        assert_eq!(day_key(t0), "2026-3-10");
        assert_eq!(day_key(t0 + 24 * 3_600_000), "2026-3-11");
    }

    #[test]
    fn mini_flag_roundtrips_in_snapshot() {
        let t0 = at(10, 9, 0);
        let mut timer = Timer::new(PersistedState::default(), t0);
        assert!(!timer.snapshot().runtime.mini);
        timer.set_mini(true);
        assert!(timer.snapshot().runtime.mini);
    }

    #[test]
    fn turning_water_off_leaves_mini_mode() {
        let t0 = at(10, 9, 0);
        let mut timer = Timer::new(PersistedState::default(), t0);
        timer.set_mini(true);
        let settings = Settings {
            water_on: false,
            ..Settings::default()
        };
        timer.update_settings(settings, t0);
        assert!(!timer.snapshot().runtime.mini);
    }

    #[test]
    fn pos_roundtrips_in_snapshot() {
        let t0 = at(10, 9, 0);
        let mut timer = Timer::new(PersistedState::default(), t0);
        assert_eq!(timer.snapshot().pos, None);
        timer.set_pos(super::super::state::Pos { x: 120, y: 480 });
        assert_eq!(
            timer.snapshot().pos,
            Some(super::super::state::Pos { x: 120, y: 480 })
        );
    }

    #[test]
    fn event_names_match_frontend_contract() {
        assert_eq!(Event::Remind.name(), "Remind");
        assert_eq!(Event::RetryRemind.name(), "RetryRemind");
        assert_eq!(Event::ReminderHide.name(), "ReminderHide");
        assert_eq!(Event::CupFull.name(), "CupFull");
        assert_eq!(Event::CupRetry.name(), "CupRetry");
    }
}
