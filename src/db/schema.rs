use rusqlite::{params, Connection, Result};

use super::models::{AppSettings, PlayerProfile};

pub fn migrate(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "
        PRAGMA journal_mode = WAL;
        PRAGMA foreign_keys = ON;

        CREATE TABLE IF NOT EXISTS subjects (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            notebook_id TEXT NOT NULL,
            local_dir TEXT NOT NULL,
            current_floor INTEGER NOT NULL DEFAULT 1,
            next_floor_unlock_at TEXT,
            stability_pct INTEGER NOT NULL DEFAULT 100,
            last_run_at TEXT
        );

        CREATE TABLE IF NOT EXISTS runs (
            id TEXT PRIMARY KEY,
            subject_id TEXT NOT NULL REFERENCES subjects(id),
            floor_number INTEGER NOT NULL,
            mode TEXT NOT NULL,
            xopp_path TEXT NOT NULL,
            source_ids_json TEXT NOT NULL,
            hp_current INTEGER NOT NULL,
            hp_max INTEGER NOT NULL,
            combo_score INTEGER NOT NULL DEFAULT 0,
            gold_earned INTEGER NOT NULL DEFAULT 0,
            xp_earned INTEGER NOT NULL DEFAULT 0,
            status TEXT NOT NULL DEFAULT 'active',
            created_at TEXT NOT NULL,
            completed_at TEXT
        );

        CREATE TABLE IF NOT EXISTS rooms (
            id TEXT PRIMARY KEY,
            run_id TEXT NOT NULL REFERENCES runs(id) ON DELETE CASCADE,
            room_index INTEGER NOT NULL,
            page_number INTEGER NOT NULL,
            kind TEXT NOT NULL,
            title TEXT NOT NULL,
            prompt_markdown TEXT NOT NULL,
            latex_display TEXT NOT NULL,
            sympy_expr TEXT NOT NULL,
            expected_units TEXT NOT NULL DEFAULT '',
            hints_json TEXT NOT NULL,
            solution_steps_json TEXT NOT NULL,
            crossroads_json TEXT NOT NULL DEFAULT '[]',
            nemesis_id TEXT,
            time_limit_sec INTEGER NOT NULL DEFAULT 300,
            hints_used INTEGER NOT NULL DEFAULT 0,
            grade TEXT,
            status TEXT NOT NULL DEFAULT 'pending',
            time_spent_sec INTEGER NOT NULL DEFAULT 0,
            card_png_path TEXT NOT NULL DEFAULT ''
        );

        CREATE TABLE IF NOT EXISTS nemesis (
            id TEXT PRIMARY KEY,
            subject_id TEXT NOT NULL REFERENCES subjects(id),
            rpg_name TEXT NOT NULL,
            topic TEXT NOT NULL,
            prompt_markdown TEXT NOT NULL,
            latex_display TEXT NOT NULL,
            sympy_expr TEXT NOT NULL,
            expected_units TEXT NOT NULL DEFAULT '',
            solution_steps_json TEXT NOT NULL,
            tier INTEGER NOT NULL DEFAULT 1,
            losses INTEGER NOT NULL DEFAULT 1,
            due_at TEXT NOT NULL,
            defeated_at TEXT
        );

        CREATE TABLE IF NOT EXISTS chests (
            id TEXT PRIMARY KEY,
            subject_id TEXT NOT NULL REFERENCES subjects(id),
            rarity TEXT NOT NULL,
            unlock_at TEXT NOT NULL,
            disarmed INTEGER NOT NULL DEFAULT 0,
            opened_at TEXT,
            reward_summary TEXT
        );

        CREATE TABLE IF NOT EXISTS player_profile (
            id INTEGER PRIMARY KEY CHECK (id = 1),
            xp INTEGER NOT NULL DEFAULT 0,
            level INTEGER NOT NULL DEFAULT 1,
            gold INTEGER NOT NULL DEFAULT 60,
            active_curses_json TEXT NOT NULL DEFAULT '[]',
            settings_json TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS lecture_mastery (
            source_id TEXT PRIMARY KEY,
            subject_id TEXT NOT NULL,
            title TEXT NOT NULL,
            mastery_pct INTEGER NOT NULL DEFAULT 0,
            last_practiced_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS daily_bounties (
            id TEXT PRIMARY KEY,
            date_utc TEXT NOT NULL,
            kind TEXT NOT NULL,
            label TEXT NOT NULL,
            progress INTEGER NOT NULL DEFAULT 0,
            target INTEGER NOT NULL,
            reward_xp INTEGER NOT NULL DEFAULT 0,
            reward_gold INTEGER NOT NULL DEFAULT 0,
            reward_chest TEXT,
            claimed INTEGER NOT NULL DEFAULT 0
        );

        CREATE TABLE IF NOT EXISTS player_relics (
            relic_id TEXT PRIMARY KEY,
            equipped INTEGER NOT NULL DEFAULT 0
        );

        CREATE TABLE IF NOT EXISTS run_bags (
            run_id TEXT PRIMARY KEY,
            base_xp INTEGER NOT NULL DEFAULT 0,
            base_gold INTEGER NOT NULL DEFAULT 0,
            multiplier REAL NOT NULL DEFAULT 1.0,
            cashed_out INTEGER NOT NULL DEFAULT 0
        );

        CREATE TABLE IF NOT EXISTS run_telemetry (
            id TEXT PRIMARY KEY,
            subject_id TEXT NOT NULL,
            topic TEXT NOT NULL,
            grade TEXT NOT NULL,
            mistake_tag TEXT,
            source_ids_json TEXT NOT NULL,
            recorded_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS player_consumables (
            item_id TEXT PRIMARY KEY,
            quantity INTEGER NOT NULL DEFAULT 0
        );

        CREATE TABLE IF NOT EXISTS player_streak (
            id INTEGER PRIMARY KEY CHECK (id = 1),
            current_days INTEGER NOT NULL DEFAULT 0,
            longest_days INTEGER NOT NULL DEFAULT 0,
            last_active_date TEXT,
            freezes_owned INTEGER NOT NULL DEFAULT 0
        );

        CREATE TABLE IF NOT EXISTS run_pacts (
            run_id TEXT PRIMARY KEY,
            pacts_json TEXT NOT NULL DEFAULT '[]',
            xp_mult REAL NOT NULL DEFAULT 1.0,
            gold_mult REAL NOT NULL DEFAULT 1.0
        );
        ",
    )?;

    seed_defaults(conn)?;
    Ok(())
}

fn seed_defaults(conn: &Connection) -> Result<()> {
    let existing_subjects: i64 =
        conn.query_row("SELECT COUNT(*) FROM subjects", [], |row| row.get(0))?;
    if existing_subjects == 0 {
        let math_nb = std::env::var("CHRONO_LOCH_MATH_NOTEBOOK").unwrap_or_default();
        let phys_nb = std::env::var("CHRONO_LOCH_PHYS_NOTEBOOK").unwrap_or_default();
        conn.execute(
            "INSERT INTO subjects (id, name, notebook_id, local_dir) VALUES (?1, ?2, ?3, ?4)",
            params!["math", "Mathematics", math_nb, ""],
        )?;
        conn.execute(
            "INSERT INTO subjects (id, name, notebook_id, local_dir) VALUES (?1, ?2, ?3, ?4)",
            params!["physics", "Physics", phys_nb, ""],
        )?;
    }

    let default_profile = PlayerProfile {
        xp: 0,
        level: 1,
        gold: 60,
        active_curses: Vec::new(),
        settings: AppSettings::default(),
    };
    let settings_json = serde_json::to_string(&default_profile.settings).unwrap_or_default();
    conn.execute(
        "INSERT OR IGNORE INTO player_profile (id, xp, level, gold, active_curses_json, settings_json) VALUES (1, 0, 1, 60, '[]', ?1)",
        params![settings_json],
    )?;
    conn.execute(
        "INSERT OR IGNORE INTO player_streak (id, current_days, longest_days, last_active_date, freezes_owned) VALUES (1, 0, 0, NULL, 0)",
        [],
    )?;

    Ok(())
}
