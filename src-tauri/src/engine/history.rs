//! 习惯反馈的纯计算：按天聚合归档、连续达标天数与本周小结。
//! 只处理聚合总量，不接触任何窗口/API，便于单元测试。

use chrono::{Datelike, Duration, Local, TimeZone};

use super::state::{DayRecord, DayState, Lang, Settings};

/// 存档保留最近多少天的聚合记录
pub const HISTORY_KEEP_DAYS: usize = 90;

/// 归档一条记录：同一天覆盖，超出保留期裁掉最旧的
pub fn push_record(history: &mut Vec<DayRecord>, record: DayRecord) {
    if let Some(existing) = history.iter_mut().find(|r| r.day_key == record.day_key) {
        *existing = record;
    } else {
        history.push(record);
    }
    let excess = history.len().saturating_sub(HISTORY_KEEP_DAYS);
    if excess > 0 {
        history.drain(0..excess);
    }
}

/// 与 timer::day_key 一致的自然日键（不补零）
fn day_key_of(date: chrono::NaiveDate) -> String {
    format!("{}-{}-{}", date.year(), date.month(), date.day())
}

fn local_date(now: i64) -> chrono::NaiveDate {
    Local
        .timestamp_millis_opt(now)
        .single()
        .map(|dt| dt.date_naive())
        .unwrap_or_else(|| Local::now().date_naive())
}

/// 本周（周一起）到今天的逐日记录；缺记录的天补零，今天的实时数据优先
pub fn week_rows(today: chrono::NaiveDate, day: &DayState, history: &[DayRecord]) -> Vec<DayRecord> {
    let monday = today - Duration::days(i64::from(today.weekday().num_days_from_monday()));
    let mut rows = Vec::new();
    let mut cursor = monday;
    while cursor <= today {
        let key = day_key_of(cursor);
        if key == day.day_key {
            rows.push(DayRecord::from_day(day));
        } else {
            rows.push(
                history
                    .iter()
                    .find(|r| r.day_key == key)
                    .cloned()
                    .unwrap_or(DayRecord {
                        day_key: key,
                        worked_ms: 0,
                        drinks: 0,
                        stand_acks: 0,
                    }),
            );
        }
        cursor += Duration::days(1);
    }
    rows
}

/// 连续达标天数：从今天往前数喝水 ≥ 目标的天；今天未达标不打断（还没过完），
/// 无记录或未达标的日子中断
pub fn streak_days(
    today: chrono::NaiveDate,
    day: &DayState,
    history: &[DayRecord],
    goal: u32,
) -> u32 {
    let find = |key: &str| -> Option<DayRecord> {
        if key == day.day_key {
            Some(DayRecord::from_day(day))
        } else {
            history.iter().find(|r| r.day_key == key).cloned()
        }
    };
    let met = |record: &DayRecord| goal > 0 && record.drinks >= goal;
    let mut streak = u32::from(find(&day_key_of(today)).is_some_and(|record| met(&record)));
    let oldest = today - Duration::days(HISTORY_KEEP_DAYS as i64);
    let mut cursor = today - Duration::days(1);
    while cursor >= oldest {
        match find(&day_key_of(cursor)) {
            Some(record) if met(&record) => streak += 1,
            _ => break,
        }
        cursor -= Duration::days(1);
    }
    streak
}

/// 本周小结数据（summary 窗口读取）
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryReport {
    pub lang: String,
    pub goal: u32,
    pub streak_days: u32,
    pub week_total_worked_ms: i64,
    pub week: Vec<DayRecord>,
}

pub fn report(now: i64, day: &DayState, history: &[DayRecord], settings: &Settings) -> HistoryReport {
    let today = local_date(now);
    let week = week_rows(today, day, history);
    let week_total_worked_ms = week.iter().map(|r| r.worked_ms).sum();
    HistoryReport {
        lang: match settings.lang {
            Lang::Zh => "zh".to_string(),
            Lang::En => "en".to_string(),
            Lang::Auto => "auto".to_string(),
        },
        goal: settings.water_goal,
        streak_days: streak_days(today, day, history, settings.water_goal),
        week_total_worked_ms,
        week,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::state::Settings;

    fn record(key: &str, drinks: u32, worked_ms: i64) -> DayRecord {
        DayRecord {
            day_key: key.into(),
            worked_ms,
            drinks,
            stand_acks: 0,
        }
    }

    fn day_state(key: &str, drinks: u32, worked_ms: i64) -> DayState {
        let mut day = DayState::fresh(key.into());
        day.drinks = drinks;
        day.worked_ms = worked_ms;
        day
    }

    #[test]
    fn push_record_dedupes_and_keeps_last_90_days() {
        let mut history = Vec::new();
        for i in 0..95 {
            push_record(&mut history, record(&format!("d{i}"), 1, i));
        }
        assert_eq!(history.len(), HISTORY_KEEP_DAYS);
        assert_eq!(history[0].day_key, "d5");
        // 同一天覆盖，不新增条目
        push_record(&mut history, record("d94", 3, 9));
        assert_eq!(history.len(), HISTORY_KEEP_DAYS);
        assert_eq!(history.last().unwrap().drinks, 3);
    }

    #[test]
    fn week_rows_start_on_monday_and_fill_missing_days() {
        // 2026-3-11 是周三
        let today = chrono::NaiveDate::from_ymd_opt(2026, 3, 11).unwrap();
        let day = day_state("2026-3-11", 2, 50_000);
        let history = vec![record("2026-3-10", 8, 100_000)];
        let rows = week_rows(today, &day, &history);
        let keys: Vec<&str> = rows.iter().map(|r| r.day_key.as_str()).collect();
        assert_eq!(keys, vec!["2026-3-9", "2026-3-10", "2026-3-11"]);
        assert_eq!(rows[0].drinks, 0);
        assert_eq!(rows[1].drinks, 8);
        assert_eq!(rows[2].worked_ms, 50_000);
    }

    #[test]
    fn streak_counts_back_until_goal_missed() {
        let today = chrono::NaiveDate::from_ymd_opt(2026, 3, 11).unwrap();
        // 今天与昨天达标，前天没达标
        let day = day_state("2026-3-11", 8, 0);
        let history = vec![
            record("2026-3-10", 8, 0),
            record("2026-3-9", 5, 0),
            record("2026-3-8", 8, 0),
        ];
        assert_eq!(streak_days(today, &day, &history, 8), 2);
        // 今天没达标不打断：只数到昨天（前天未达标）
        let day = day_state("2026-3-11", 3, 0);
        assert_eq!(streak_days(today, &day, &history, 8), 1);
        // 今天已达标、昨天未达标：当天计 1 天
        let history = vec![record("2026-3-10", 5, 0)];
        let day = day_state("2026-3-11", 8, 0);
        assert_eq!(streak_days(today, &day, &history, 8), 1);
        // 今天未达标、昨天未达标：连续 0 天
        let day = day_state("2026-3-11", 3, 0);
        assert_eq!(streak_days(today, &day, &history, 8), 0);
    }

    #[test]
    fn report_sums_week_and_reports_streak() {
        let now = chrono::Local
            .with_ymd_and_hms(2026, 3, 11, 9, 0, 0)
            .earliest()
            .expect("valid local datetime")
            .timestamp_millis();
        let settings = Settings::default();
        let day = day_state("2026-3-11", 8, 30_000);
        let history = vec![record("2026-3-10", 8, 60_000), record("2026-3-9", 2, 90_000)];
        let report = report(now, &day, &history, &settings);
        // 周三 → 周一到今天共 3 行
        assert_eq!(report.week.len(), 3);
        assert_eq!(report.week_total_worked_ms, 60_000 + 90_000 + 30_000);
        assert_eq!(report.streak_days, 2);
        assert_eq!(report.goal, 8);
        assert_eq!(report.lang, "auto");
    }
}
