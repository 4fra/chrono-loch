use chrono::{DateTime, NaiveDate, Utc};

use crate::db::v3_models::PlayerStreak;

pub fn today_utc(now: DateTime<Utc>) -> String {
    now.format("%Y-%m-%d").to_string()
}

/// Checks whether missed UTC days consume a streak freeze or reset the streak.
pub fn refresh_streak(streak: &mut PlayerStreak, now: DateTime<Utc>) -> Option<String> {
    let last_str = streak.last_active_date.as_deref()?;
    let last = NaiveDate::parse_from_str(last_str, "%Y-%m-%d").ok()?;
    let today = now.date_naive();
    let gap = (today - last).num_days();

    if gap == 2 && streak.current_days > 0 && streak.freezes_owned > 0 {
        streak.freezes_owned -= 1;
        let yesterday = today - chrono::Duration::days(1);
        streak.last_active_date = Some(yesterday.format("%Y-%m-%d").to_string());
        Some("STREAK FROZEN (-1 FREEZE)".to_string())
    } else if gap >= 2 && streak.current_days > 0 {
        streak.current_days = 0;
        Some("STREAK RESET".to_string())
    } else {
        None
    }
}

/// Records daily completion activity; returns true when streak state changed.
pub fn record_daily_activity(streak: &mut PlayerStreak, now: DateTime<Utc>) -> bool {
    let _ = refresh_streak(streak, now);
    let today_s = today_utc(now);
    if streak.last_active_date.as_deref() == Some(today_s.as_str()) {
        return false;
    }

    let today = now.date_naive();
    let consecutive = streak
        .last_active_date
        .as_deref()
        .and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
        .map(|last| (today - last).num_days() == 1)
        .unwrap_or(false);

    streak.current_days = if consecutive {
        streak.current_days + 1
    } else {
        1
    };
    if streak.current_days > streak.longest_days {
        streak.longest_days = streak.current_days;
    }
    streak.last_active_date = Some(today_s);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn utc_day(y: i32, m: u32, d: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(y, m, d, 12, 0, 0).unwrap()
    }

    #[test]
    fn consecutive_freeze_and_reset_work() {
        let mut s = PlayerStreak::default();
        assert!(record_daily_activity(&mut s, utc_day(2026, 12, 20)));
        assert_eq!(s.current_days, 1);
        assert!(!record_daily_activity(&mut s, utc_day(2026, 12, 20)));
        assert!(record_daily_activity(&mut s, utc_day(2026, 12, 21)));
        assert_eq!(s.current_days, 2);

        // 1 missed day (Dec 22) saved by freeze on Dec 23.
        s.freezes_owned = 1;
        let msg = refresh_streak(&mut s, utc_day(2026, 12, 23));
        assert_eq!(msg.as_deref(), Some("STREAK FROZEN (-1 FREEZE)"));
        assert_eq!(s.freezes_owned, 0);
        assert!(record_daily_activity(&mut s, utc_day(2026, 12, 23)));
        assert_eq!(s.current_days, 3);
        assert_eq!(s.longest_days, 3);

        // Missed day without freeze resets.
        let reset = refresh_streak(&mut s, utc_day(2026, 12, 26));
        assert_eq!(reset.as_deref(), Some("STREAK RESET"));
        assert_eq!(s.current_days, 0);
    }
}
