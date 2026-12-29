use chrono::{DateTime, Utc};

use crate::db::v2_models::LectureMastery;

pub fn mastery_delta(grade: &str) -> i64 {
    match grade {
        "S" | "A" => 25,
        "B" | "C" => 15,
        _ => -5,
    }
}

pub fn update_mastery(
    existing: Option<&LectureMastery>,
    source_id: &str,
    subject_id: &str,
    title: &str,
    grade: &str,
    now: DateTime<Utc>,
) -> LectureMastery {
    let base = existing.map(|m| m.mastery_pct).unwrap_or(0);
    let next = (base + mastery_delta(grade)).clamp(0, 100);
    LectureMastery {
        source_id: source_id.to_string(),
        subject_id: subject_id.to_string(),
        title: title.to_string(),
        mastery_pct: next,
        last_practiced_at: now.to_rfc3339(),
    }
}

pub fn is_rusted(m: &LectureMastery, now: DateTime<Utc>) -> bool {
    DateTime::parse_from_rfc3339(&m.last_practiced_at)
        .map(|dt| now.signed_duration_since(dt.with_timezone(&Utc)).num_days() > 7)
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Duration;

    #[test]
    fn updates_mastery_and_detects_rust() {
        let now = Utc::now();
        let m1 = update_mastery(None, "s1", "math", "Lecture 1", "S", now);
        assert_eq!(m1.mastery_pct, 25);
        assert!(!is_rusted(&m1, now));

        let old = LectureMastery {
            last_practiced_at: (now - Duration::days(9)).to_rfc3339(),
            ..m1.clone()
        };
        assert!(is_rusted(&old, now));

        let m2 = update_mastery(Some(&old), "s1", "math", "Lecture 1", "FAIL", now);
        assert_eq!(m2.mastery_pct, 20);
        assert!(!is_rusted(&m2, now));
    }
}
