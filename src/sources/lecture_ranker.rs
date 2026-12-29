use std::collections::HashSet;

use chrono::{Datelike, NaiveDate, Utc};
use regex::Regex;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NlmSource {
    pub id: String,
    pub title: String,
    #[serde(rename = "type")]
    pub source_type: String,
    pub url: Option<String>,
    pub status: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RankedSource {
    pub id: String,
    pub title: String,
    pub source_type: String,
    pub lecture_num: Option<u32>,
    pub parsed_date: Option<String>,
    pub score: i64,
}

fn normalize_title(title: &str) -> String {
    title
        .trim()
        .to_lowercase()
        .trim_end_matches(".m4a")
        .trim_end_matches(".pdf")
        .to_string()
}

fn infer_academic_year(month: u32, day: u32, today: NaiveDate) -> i32 {
    let mut year = today.year();
    if month > today.month() + 2 || (month == today.month() && day > today.day() + 14) {
        year -= 1;
    }
    year
}

fn parse_score(title: &str, today: NaiveDate) -> (Option<NaiveDate>, Option<u32>, i64) {
    let lower = title.to_lowercase();
    let re_iso = Regex::new(r"(\d{4})-(\d{2})-(\d{2})").unwrap();
    let re_compact = Regex::new(r"(20\d{2})(\d{2})(\d{2})").unwrap();
    let re_dm = Regex::new(r"(\d{1,2})\.(\d{2})(?:\b|$)").unwrap();
    let re_lec = Regex::new(
        r"(?:lecture|exercise|lab|tutorial|wyk[łl]ad|cwiczenia|ćwiczenia)\s+(\d+)(?:\s*(?:and|&|i)\s*(\d+))?",
    )
    .unwrap();

    let mut date: Option<NaiveDate> = None;
    if let Some(c) = re_iso.captures(&lower) {
        if let (Ok(y), Ok(m), Ok(d)) = (c[1].parse(), c[2].parse(), c[3].parse()) {
            date = NaiveDate::from_ymd_opt(y, m, d);
        }
    } else if let Some(c) = re_compact.captures(&lower) {
        if let (Ok(y), Ok(m), Ok(d)) = (c[1].parse(), c[2].parse(), c[3].parse()) {
            date = NaiveDate::from_ymd_opt(y, m, d);
        }
    } else if let Some(c) = re_dm.captures(&lower) {
        if let (Ok(d), Ok(m)) = (c[1].parse::<u32>(), c[2].parse::<u32>()) {
            if (1..=12).contains(&m) && (1..=31).contains(&d) {
                let y = infer_academic_year(m, d, today);
                date = NaiveDate::from_ymd_opt(y, m, d);
            }
        }
    }

    let lec_num: Option<u32> = re_lec.captures(&lower).and_then(|c| {
        let second = c.get(2).and_then(|m| m.as_str().parse::<u32>().ok());
        second.or_else(|| c[1].parse::<u32>().ok())
    });

    // Date dominates (days since epoch * 1000); lecture number breaks ties or ranks undated files.
    let date_score = date
        .map(|d| (d.num_days_from_ce() as i64) * 1000)
        .unwrap_or(0);
    let lec_score = lec_num.map(|n| n as i64 * 10).unwrap_or(0);
    let kind_bonus = if lower.contains("lecture")
        || lower.contains("wykład")
        || lower.contains("wyklad")
    {
        5
    } else if lower.contains("exercise")
        || lower.contains("tutorial")
        || lower.contains("ćwiczenia")
        || lower.contains("cwiczenia")
    {
        4
    } else {
        0
    };
    let score = date_score + lec_score + kind_bonus;
    (date, lec_num, score)
}

pub fn rank_latest_sources(sources: &[NlmSource], limit: usize) -> Vec<RankedSource> {
    rank_latest_sources_at(sources, limit, Utc::now().date_naive())
}

pub fn rank_latest_sources_at(
    sources: &[NlmSource],
    limit: usize,
    today: NaiveDate,
) -> Vec<RankedSource> {
    let mut seen: HashSet<String> = HashSet::new();
    let mut ranked: Vec<RankedSource> = Vec::new();

    for s in sources {
        if s.status != 2 {
            continue;
        }
        let norm = normalize_title(&s.title);
        if norm.is_empty() || norm == "chronoloch progress log" || !seen.insert(norm) {
            continue;
        }
        let (date, lec_num, score) = parse_score(&s.title, today);
        ranked.push(RankedSource {
            id: s.id.clone(),
            title: s.title.clone(),
            source_type: s.source_type.clone(),
            lecture_num: lec_num,
            parsed_date: date.map(|d| d.format("%Y-%m-%d").to_string()),
            score,
        });
    }

    ranked.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| b.title.cmp(&a.title)));
    if limit > 0 {
        ranked.truncate(limit);
    }
    ranked
}

#[cfg(test)]
mod tests {
    use super::*;

    fn src(id: &str, title: &str, status: i64) -> NlmSource {
        NlmSource {
            id: id.into(),
            title: title.into(),
            source_type: "audio".into(),
            url: None,
            status,
        }
    }

    #[test]
    fn ranks_sources_chronologically_and_deduplicates() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 29).unwrap();
        let input = vec![
            src("1", "2026-10-06-Note-15-49.pdf", 2),
            src("2", "2026-10-06-Note-15-49.pdf", 2),
            src("3", "Lecture 11 - 18.12 (recording)", 2),
            src("4", "Lecture 2 math.m4a", 2),
            src("5", "Lecture 9 - 04.12 (recording)", 2),
            src("6", "Exercise 8 - 21.12 (recording)", 2),
            src("7", "2026-12-21-Note-08-38.pdf", 2),
            src("8", "Lecture 12 - 28.12 (failed)", 3),
            src("9", "20261015_Physics_Dynamics_Friction.pdf", 2),
            src("10", "rationals.pdf", 2),
            src("11", "ChronoLoch Progress Log", 2),
        ];

        let top = rank_latest_sources_at(&input, 6, today);
        assert_eq!(top.len(), 6);
        assert!(!top.iter().any(|s| s.id == "11"));
        assert!(top[0].title.contains("21.12") || top[0].title.contains("2026-12-21"));
        assert!(top[1].title.contains("21.12") || top[1].title.contains("2026-12-21"));
        assert_eq!(top[2].title, "Lecture 11 - 18.12 (recording)");
        assert_eq!(top[3].title, "Lecture 9 - 04.12 (recording)");
        // Failed source (status 3) and duplicate must not appear.
        assert!(!top.iter().any(|s| s.id == "8"));
        let dup_count = rank_latest_sources_at(&input, 20, today)
            .iter()
            .filter(|s| s.title == "2026-10-06-Note-15-49.pdf")
            .count();
        assert_eq!(dup_count, 1);
    }
}
