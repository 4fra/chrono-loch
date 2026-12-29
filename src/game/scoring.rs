use crate::db::models::{Curse, PlayerProfile, RoomKind};

pub const HINT_GOLD_COST: i64 = 20;

pub fn is_room_finalized(status: &str) -> bool {
    matches!(status, "cleared" | "retreated")
}

pub fn can_view_steps(status: &str) -> bool {
    is_room_finalized(status)
}

pub fn xp_for_level(level: i64) -> i64 {
    120 + (level - 1) * 80
}

pub fn level_from_xp(mut xp: i64) -> i64 {
    let mut level = 1;
    while xp >= xp_for_level(level) {
        xp -= xp_for_level(level);
        level += 1;
    }
    level
}

pub fn combo_rank(combo: i64) -> &'static str {
    match combo {
        0 => "D",
        1 => "C",
        2 => "B",
        3 => "A",
        4 => "S",
        _ => "SSS",
    }
}

pub fn room_reward(kind: RoomKind, grade: &str, combo: i64, curse_count: usize) -> (i64, i64) {
    let (base_xp, base_gold) = match kind {
        RoomKind::Warmup => (40, 20),
        RoomKind::Sprint => (60, 60),
        RoomKind::Altar => (50, 25),
        RoomKind::Mystery => (75, 45),
        RoomKind::Nemesis => (150, 110),
        RoomKind::Miniboss => (85, 50),
        RoomKind::Boss => (160, 100),
        RoomKind::Disarm => (35, 25),
        RoomKind::Spark => (25, 15),
        RoomKind::Drill => (55, 35),
        RoomKind::Exam => (90, 60),
        RoomKind::Crossroads => (50, 25),
    };
    let grade_mult = match grade {
        "S" => 1.35,
        "A" => 1.15,
        "B" => 1.0,
        "C" => 0.8,
        _ => 0.0,
    };
    let combo_mult = 1.0 + (combo.min(5) as f64) * 0.1;
    let curse_penalty = (1.0 - (curse_count as f64) * 0.05).max(0.75);
    let xp = ((base_xp as f64) * grade_mult * combo_mult * curse_penalty).round() as i64;
    let gold = ((base_gold as f64) * grade_mult * combo_mult).round() as i64;
    (xp, gold)
}

pub fn apply_xp_gold(profile: &mut PlayerProfile, xp: i64, gold: i64) {
    profile.xp += xp.max(0);
    profile.gold += gold.max(0);
    profile.level = level_from_xp(profile.xp);
}

pub fn charge_hint(profile: &mut PlayerProfile, hp_current: &mut i64) -> &'static str {
    if profile.gold >= HINT_GOLD_COST {
        profile.gold -= HINT_GOLD_COST;
        "GOLD -20G"
    } else if *hp_current > 1 {
        *hp_current -= 1;
        "SHIELD -1 HP"
    } else {
        "FREE EMERGENCY HINT"
    }
}

pub fn curse_label_for_tag(tag: &str) -> Option<&'static str> {
    match tag {
        "sign_error" => Some("CURSE: SIGN ERROR"),
        "missing_units" | "wrong_units" => Some("CURSE: MISSING UNITS"),
        "algebra_slip" => Some("CURSE: ALGEBRA SLIP"),
        _ => None,
    }
}

pub fn apply_mistake_curse(profile: &mut PlayerProfile, mistake_tag: Option<&str>) {
    let Some(tag) = mistake_tag else { return };
    let Some(label) = curse_label_for_tag(tag) else {
        return;
    };
    if let Some(existing) = profile.active_curses.iter_mut().find(|c| c.tag == tag) {
        existing.clean_streak = 0;
    } else if profile.active_curses.len() < 3 {
        profile.active_curses.push(Curse {
            tag: tag.to_string(),
            label: label.to_string(),
            clean_streak: 0,
        });
    }
}

/// Advances clean streak on active curses; returns number of curses dispelled.
pub fn advance_clean_curses(profile: &mut PlayerProfile) -> usize {
    let mut dispelled = 0;
    profile.active_curses.retain_mut(|c| {
        c.clean_streak += 1;
        if c.clean_streak >= 3 {
            dispelled += 1;
            false
        } else {
            true
        }
    });
    if dispelled > 0 {
        apply_xp_gold(profile, (dispelled as i64) * 40, (dispelled as i64) * 25);
    }
    dispelled
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::models::AppSettings;

    fn profile() -> PlayerProfile {
        PlayerProfile {
            xp: 0,
            level: 1,
            gold: 60,
            active_curses: vec![],
            settings: AppSettings::default(),
        }
    }

    #[test]
    fn combo_and_curse_dispel_work() {
        assert_eq!(combo_rank(0), "D");
        assert_eq!(combo_rank(4), "S");
        assert_eq!(combo_rank(9), "SSS");
        assert!(is_room_finalized("cleared"));
        assert!(is_room_finalized("retreated"));
        assert!(!is_room_finalized("pending"));
        assert!(!is_room_finalized("choice_pending"));
        assert!(can_view_steps("cleared"));
        assert!(can_view_steps("retreated"));
        assert!(!can_view_steps("pending"));
        assert!(!can_view_steps("choice_pending"));

        let mut p = profile();
        apply_mistake_curse(&mut p, Some("sign_error"));
        assert_eq!(p.active_curses.len(), 1);
        assert_eq!(advance_clean_curses(&mut p), 0);
        assert_eq!(advance_clean_curses(&mut p), 0);
        assert_eq!(advance_clean_curses(&mut p), 1);
        assert!(p.active_curses.is_empty());
        assert_eq!(p.xp, 40);
    }
}
