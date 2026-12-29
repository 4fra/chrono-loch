use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Subject {
    pub id: String,
    pub name: String,
    pub notebook_id: String,
    pub local_dir: String,
    pub current_floor: i64,
    pub next_floor_unlock_at: Option<String>,
    pub stability_pct: i64,
    pub last_run_at: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RunMode { Campaign, Arena, Disarm, Spark, Drill, Exam }

impl RunMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Campaign => "campaign", Self::Arena => "arena", Self::Disarm => "disarm",
            Self::Spark => "spark", Self::Drill => "drill", Self::Exam => "exam",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s {
            "arena" => Self::Arena, "disarm" => Self::Disarm, "spark" => Self::Spark,
            "drill" => Self::Drill, "exam" => Self::Exam, _ => Self::Campaign,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Run {
    pub id: String,
    pub subject_id: String,
    pub floor_number: i64,
    pub mode: RunMode,
    pub xopp_path: String,
    pub source_ids: Vec<String>,
    pub hp_current: i64,
    pub hp_max: i64,
    pub combo_score: i64,
    pub gold_earned: i64,
    pub xp_earned: i64,
    pub status: String,
    pub created_at: String,
    pub completed_at: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RoomKind {
    Warmup, Crossroads, Sprint, Altar, Mystery, Nemesis, Miniboss, Boss, Disarm, Spark, Drill, Exam,
}

impl RoomKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Warmup => "warmup", Self::Crossroads => "crossroads", Self::Sprint => "sprint",
            Self::Altar => "altar", Self::Mystery => "mystery", Self::Nemesis => "nemesis",
            Self::Miniboss => "miniboss", Self::Boss => "boss", Self::Disarm => "disarm",
            Self::Spark => "spark", Self::Drill => "drill", Self::Exam => "exam",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s {
            "warmup" => Self::Warmup, "crossroads" => Self::Crossroads, "sprint" => Self::Sprint,
            "altar" => Self::Altar, "mystery" => Self::Mystery, "nemesis" => Self::Nemesis,
            "miniboss" => Self::Miniboss, "boss" => Self::Boss, "disarm" => Self::Disarm,
            "spark" => Self::Spark, "drill" => Self::Drill, "exam" => Self::Exam, _ => Self::Warmup,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Warmup => "WARMUP", Self::Crossroads => "CROSSROADS", Self::Sprint => "SPRINT 2X GOLD",
            Self::Altar => "ALTAR +1 HP", Self::Mystery => "MYSTERY ?", Self::Nemesis => "NEMESIS REVENGE",
            Self::Miniboss => "MINIBOSS", Self::Boss => "FLOOR BOSS", Self::Disarm => "CHEST DISARM",
            Self::Spark => "1-MIN SPARK", Self::Drill => "DRILL SNIPER", Self::Exam => "EXAM BOSS",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrossroadsOption {
    pub kind: RoomKind,
    pub title: String,
    pub prompt_markdown: String,
    pub latex_display: String,
    pub sympy_expr: String,
    pub expected_units: String,
    pub hints: Vec<String>,
    pub solution_steps: Vec<String>,
    pub time_limit_sec: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Room {
    pub id: String,
    pub run_id: String,
    pub room_index: i64,
    pub page_number: i64,
    pub kind: RoomKind,
    pub title: String,
    pub prompt_markdown: String,
    pub latex_display: String,
    pub sympy_expr: String,
    pub expected_units: String,
    pub hints: Vec<String>,
    pub solution_steps: Vec<String>,
    pub crossroads_options: Vec<CrossroadsOption>,
    pub nemesis_id: Option<String>,
    pub time_limit_sec: i64,
    pub hints_used: i64,
    pub grade: Option<String>,
    pub status: String,
    pub time_spent_sec: i64,
    pub card_png_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NemesisEnemy {
    pub id: String,
    pub subject_id: String,
    pub rpg_name: String,
    pub topic: String,
    pub prompt_markdown: String,
    pub latex_display: String,
    pub sympy_expr: String,
    pub expected_units: String,
    pub solution_steps: Vec<String>,
    pub tier: i64,
    pub losses: i64,
    pub due_at: String,
    pub defeated_at: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ChestRarity {
    Bronze,
    Silver,
    Gold,
}

impl ChestRarity {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Bronze => "bronze",
            Self::Silver => "silver",
            Self::Gold => "gold",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s {
            "silver" => Self::Silver,
            "gold" => Self::Gold,
            _ => Self::Bronze,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Chest {
    pub id: String,
    pub subject_id: String,
    pub rarity: ChestRarity,
    pub unlock_at: String,
    pub disarmed: bool,
    pub opened_at: Option<String>,
    pub reward_summary: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Curse {
    pub tag: String,
    pub label: String,
    pub clean_streak: i64,
}

fn default_vision_provider() -> String {
    "ollama".to_string()
}

fn default_ollama_url() -> String {
    "http://127.0.0.1:11434".to_string()
}

fn default_ollama_model() -> String {
    "qwen3.5:9b".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub cooldown_hours: i64,
    pub dev_bypass_cooldown: bool,
    pub default_lecture_count: usize,
    pub page_orientation: String,
    pub runs_dir: String,
    #[serde(default = "default_vision_provider")]
    pub vision_provider: String,
    #[serde(default = "default_ollama_url")]
    pub ollama_url: String,
    #[serde(default = "default_ollama_model")]
    pub ollama_model: String,
    pub gemini_api_key: String,
    #[serde(default)]
    pub obsidian_vault_dir: String,
    pub muted: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        let base = dirs::data_local_dir()
            .unwrap_or_else(|| std::path::PathBuf::from("/tmp"))
            .join("chrono-loch")
            .join("runs");
        Self {
            cooldown_hours: 16,
            dev_bypass_cooldown: false,
            default_lecture_count: 6,
            page_orientation: "landscape".to_string(),
            runs_dir: base.to_string_lossy().to_string(),
            vision_provider: default_vision_provider(),
            ollama_url: default_ollama_url(),
            ollama_model: default_ollama_model(),
            gemini_api_key: String::new(),
            obsidian_vault_dir: String::new(),
            muted: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayerProfile {
    pub xp: i64,
    pub level: i64,
    pub gold: i64,
    pub active_curses: Vec<Curse>,
    pub settings: AppSettings,
}
