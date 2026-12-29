use std::collections::HashMap;

use chrono::{DateTime, Duration, Utc};

use crate::db::v2_models::{LectureMastery, TelemetryEntry};

pub const EXAM_REQUIRED_LECTURES: usize = 2;
pub const EXAM_MASTERY_THRESHOLD: i64 = 60;

#[derive(Debug, Clone, Default)]
pub struct SubjectStats {
    pub total_attempts: usize,
    pub total_clears: usize,
    pub accuracy_pct: i64,
    pub s_rank_pct: i64,
    pub grade_counts: [(String, usize); 5],
    pub top_mistakes: Vec<(String, usize)>,
    pub weakest_focus: Option<String>,
    pub exam_ready_lectures: usize,
    pub exam_required_lectures: usize,
}

impl SubjectStats {
    pub fn exam_ready(&self) -> bool {
        self.exam_ready_lectures >= self.exam_required_lectures
    }

    pub fn exam_progress_label(&self) -> String {
        format!(
            "Exam unlocks at {}/{} lectures >= {}% mastery",
            self.exam_ready_lectures, self.exam_required_lectures, EXAM_MASTERY_THRESHOLD
        )
    }
}

pub fn compute_subject_stats(
    telemetry: &[TelemetryEntry],
    mastery: &[LectureMastery],
    now: DateTime<Utc>,
) -> SubjectStats {
    let total_attempts = telemetry.len();
    let mut s = 0usize;
    let mut a = 0usize;
    let mut b = 0usize;
    let mut c = 0usize;
    let mut fail = 0usize;

    for t in telemetry {
        match t.grade.as_str() {
            "S" => s += 1,
            "A" => a += 1,
            "B" => b += 1,
            "C" => c += 1,
            _ => fail += 1,
        }
    }

    let total_clears = s + a + b + c;
    let accuracy_pct = if total_attempts == 0 {
        0
    } else {
        ((total_clears as f64 / total_attempts as f64) * 100.0).round() as i64
    };
    let s_rank_pct = if total_attempts == 0 {
        0
    } else {
        ((s as f64 / total_attempts as f64) * 100.0).round() as i64
    };

    let cutoff = now - Duration::days(7);
    let mut recent_counts: HashMap<String, usize> = HashMap::new();
    let mut all_counts: HashMap<String, usize> = HashMap::new();
    for t in telemetry {
        if let Some(ref tag) = t.mistake_tag {
            if !tag.trim().is_empty() {
                *all_counts.entry(tag.clone()).or_insert(0) += 1;
                if let Ok(dt) = DateTime::parse_from_rfc3339(&t.recorded_at) {
                    if dt.with_timezone(&Utc) >= cutoff {
                        *recent_counts.entry(tag.clone()).or_insert(0) += 1;
                    }
                }
            }
        }
    }

    let chosen = if recent_counts.is_empty() {
        all_counts
    } else {
        recent_counts
    };
    let mut top_mistakes: Vec<(String, usize)> = chosen.into_iter().collect();
    top_mistakes.sort_by(|x, y| y.1.cmp(&x.1).then_with(|| x.0.cmp(&y.0)));
    top_mistakes.truncate(5);

    let weakest_focus = top_mistakes
        .first()
        .map(|(tag, _)| tag.clone())
        .or_else(|| {
            mastery
                .iter()
                .min_by_key(|m| m.mastery_pct)
                .map(|m| m.title.clone())
        });

    let exam_ready_lectures = mastery
        .iter()
        .filter(|m| m.mastery_pct >= EXAM_MASTERY_THRESHOLD)
        .count();

    SubjectStats {
        total_attempts,
        total_clears,
        accuracy_pct,
        s_rank_pct,
        grade_counts: [
            ("S".into(), s),
            ("A".into(), a),
            ("B".into(), b),
            ("C".into(), c),
            ("FAIL".into(), fail),
        ],
        top_mistakes,
        weakest_focus,
        exam_ready_lectures,
        exam_required_lectures: EXAM_REQUIRED_LECTURES,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(grade: &str, mistake: Option<&str>, recorded_at: &str) -> TelemetryEntry {
        TelemetryEntry {
            id: "x".into(),
            subject_id: "math".into(),
            topic: "Limits".into(),
            grade: grade.into(),
            mistake_tag: mistake.map(|s| s.into()),
            source_ids: vec!["s1".into()],
            recorded_at: recorded_at.into(),
        }
    }

    #[test]
    fn computes_accuracy_mistakes_and_exam_readiness() {
        let now = Utc::now();
        let recent = now.to_rfc3339();
        let tel = vec![
            entry("S", None, &recent),
            entry("A", None, &recent),
            entry("FAIL", Some("sign_error"), &recent),
            entry("FAIL", Some("sign_error"), &recent),
            entry("FAIL", Some("algebra_slip"), &recent),
        ];
        let mastery = vec![
            LectureMastery {
                source_id: "s1".into(),
                subject_id: "math".into(),
                title: "L1".into(),
                mastery_pct: 80,
                last_practiced_at: recent.clone(),
            },
            LectureMastery {
                source_id: "s2".into(),
                subject_id: "math".into(),
                title: "L2".into(),
                mastery_pct: 65,
                last_practiced_at: recent,
            },
        ];
        let stats = compute_subject_stats(&tel, &mastery, now);
        assert_eq!(stats.total_attempts, 5);
        assert_eq!(stats.total_clears, 2);
        assert_eq!(stats.accuracy_pct, 40);
        assert_eq!(stats.s_rank_pct, 20);
        assert_eq!(stats.weakest_focus.as_deref(), Some("sign_error"));
        assert!(stats.exam_ready());
    }
}
