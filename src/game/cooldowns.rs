use chrono::{DateTime, Duration, Utc};

use crate::db::models::{Chest, ChestRarity, Subject};

pub const MAX_CHEST_SLOTS: usize = 3;

pub fn floor_lock_remaining_sec(subject: &Subject, dev_bypass: bool, now: DateTime<Utc>) -> i64 {
    if dev_bypass {
        return 0;
    }
    let Some(ref raw) = subject.next_floor_unlock_at else {
        return 0;
    };
    let Ok(unlock_at) = DateTime::parse_from_rfc3339(raw) else {
        return 0;
    };
    let rem = unlock_at.with_timezone(&Utc).signed_duration_since(now).num_seconds();
    rem.max(0)
}

pub fn lock_next_floor(subject: &mut Subject, cooldown_hours: i64, now: DateTime<Utc>) {
    subject.current_floor += 1;
    let clamped = cooldown_hours.clamp(1, 72);
    subject.next_floor_unlock_at = Some((now + Duration::hours(clamped)).to_rfc3339());
    subject.last_run_at = Some(now.to_rfc3339());
    subject.stability_pct = 100;
}

pub fn refresh_stability_rust(subject: &mut Subject, now: DateTime<Utc>) {
    let Some(ref raw) = subject.last_run_at else {
        return;
    };
    let Ok(last) = DateTime::parse_from_rfc3339(raw) else {
        return;
    };
    let idle_hours = now.signed_duration_since(last.with_timezone(&Utc)).num_hours();
    if idle_hours <= 48 {
        return;
    }
    let extra_days = (idle_hours - 48) / 24;
    let decay = 5 + extra_days * 5;
    subject.stability_pct = (100 - decay).clamp(40, 100);
}

pub fn chest_duration_hours(rarity: ChestRarity) -> i64 {
    match rarity {
        ChestRarity::Bronze => 2,
        ChestRarity::Silver => 6,
        ChestRarity::Gold => 12,
    }
}

pub fn roll_chest_rarity(s_rank_count: usize, floor: i64) -> ChestRarity {
    if s_rank_count >= 3 || floor % 3 == 0 {
        ChestRarity::Gold
    } else if s_rank_count >= 1 {
        ChestRarity::Silver
    } else {
        ChestRarity::Bronze
    }
}

pub fn build_chest(subject_id: &str, rarity: ChestRarity, now: DateTime<Utc>) -> Chest {
    let hours = chest_duration_hours(rarity);
    Chest {
        id: uuid::Uuid::new_v4().to_string(),
        subject_id: subject_id.to_string(),
        rarity,
        unlock_at: (now + Duration::hours(hours)).to_rfc3339(),
        disarmed: false,
        opened_at: None,
        reward_summary: None,
    }
}

pub fn chest_remaining_sec(chest: &Chest, now: DateTime<Utc>) -> i64 {
    if chest.disarmed || chest.opened_at.is_some() {
        return 0;
    }
    let Ok(unlock_at) = DateTime::parse_from_rfc3339(&chest.unlock_at) else {
        return 0;
    };
    unlock_at
        .with_timezone(&Utc)
        .signed_duration_since(now)
        .num_seconds()
        .max(0)
}

pub fn chest_reward(rarity: ChestRarity) -> (i64, i64, String) {
    match rarity {
        ChestRarity::Bronze => (40, 35, "BRONZE // +40 XP, +35G".to_string()),
        ChestRarity::Silver => (90, 75, "SILVER // +90 XP, +75G".to_string()),
        ChestRarity::Gold => (180, 150, "GOLD // +180 XP, +150G".to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn subject() -> Subject {
        Subject {
            id: "physics".into(),
            name: "Physics".into(),
            notebook_id: "nb".into(),
            local_dir: "/tmp".into(),
            current_floor: 1,
            next_floor_unlock_at: None,
            stability_pct: 100,
            last_run_at: None,
        }
    }

    #[test]
    fn floor_lock_and_dev_bypass() {
        let now = Utc::now();
        let mut s = subject();
        lock_next_floor(&mut s, 16, now);
        assert_eq!(s.current_floor, 2);
        assert!(floor_lock_remaining_sec(&s, false, now) > 15 * 3600);
        assert_eq!(floor_lock_remaining_sec(&s, true, now), 0);
    }

    #[test]
    fn soft_rust_never_zeroes_progress() {
        let now = Utc::now();
        let mut s = subject();
        s.last_run_at = Some((now - Duration::hours(120)).to_rfc3339());
        refresh_stability_rust(&mut s, now);
        assert!(s.stability_pct >= 40 && s.stability_pct < 100);
    }

    #[test]
    fn chest_disarm_unlocks_immediately() {
        let now = Utc::now();
        let mut c = build_chest("physics", ChestRarity::Gold, now);
        assert!(chest_remaining_sec(&c, now) > 11 * 3600);
        c.disarmed = true;
        assert_eq!(chest_remaining_sec(&c, now), 0);
    }
}
