use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct PlayerStreak {
    pub current_days: i64,
    pub longest_days: i64,
    pub last_active_date: Option<String>,
    pub freezes_owned: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RunPactState {
    pub run_id: String,
    pub pacts: Vec<String>,
    pub xp_mult: f64,
    pub gold_mult: f64,
}
