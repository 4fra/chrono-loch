use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LectureMastery {
    pub source_id: String,
    pub subject_id: String,
    pub title: String,
    pub mastery_pct: i64,
    pub last_practiced_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DailyBounty {
    pub id: String,
    pub date_utc: String,
    pub kind: String,
    pub label: String,
    pub progress: i64,
    pub target: i64,
    pub reward_xp: i64,
    pub reward_gold: i64,
    pub reward_chest: Option<String>,
    pub claimed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RunBag {
    pub run_id: String,
    pub base_xp: i64,
    pub base_gold: i64,
    pub multiplier: f64,
    pub cashed_out: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TelemetryEntry {
    pub id: String,
    pub subject_id: String,
    pub topic: String,
    pub grade: String,
    pub mistake_tag: Option<String>,
    pub source_ids: Vec<String>,
    pub recorded_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DebriefSummary {
    pub subject_name: String,
    pub mode_label: String,
    pub rooms_cleared: usize,
    pub total_rooms: usize,
    pub base_xp: i64,
    pub base_gold: i64,
    pub multiplier: f64,
    pub final_xp: i64,
    pub final_gold: i64,
    pub shield_broken: bool,
    pub leveled_up: bool,
    pub new_level: i64,
    pub dropped_chest: Option<String>,
    pub gate_lock_hours: Option<i64>,
    pub nlm_sync_note: String,
    pub obsidian_export_note: String,
    pub pact_summary: String,
    pub streak_days: i64,
}
