use rusqlite::{params, Result};

use super::models::{
    AppSettings, Chest, ChestRarity, Curse, NemesisEnemy, PlayerProfile, Subject,
};
use super::Database;

impl Database {
    pub fn list_subjects(&self) -> Result<Vec<Subject>> {
        let conn = self.lock();
        let mut stmt = conn.prepare(
            "SELECT id, name, notebook_id, local_dir, current_floor, next_floor_unlock_at, stability_pct, last_run_at
             FROM subjects ORDER BY id ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(Subject {
                id: row.get(0)?,
                name: row.get(1)?,
                notebook_id: row.get(2)?,
                local_dir: row.get(3)?,
                current_floor: row.get(4)?,
                next_floor_unlock_at: row.get(5)?,
                stability_pct: row.get(6)?,
                last_run_at: row.get(7)?,
            })
        })?;
        rows.collect()
    }

    pub fn get_subject(&self, id: &str) -> Result<Option<Subject>> {
        let subjects = self.list_subjects()?;
        Ok(subjects.into_iter().find(|s| s.id == id))
    }

    pub fn update_subject_notebook(&self, id: &str, notebook_id: &str, local_dir: &str) -> Result<()> {
        let conn = self.lock();
        conn.execute(
            "UPDATE subjects SET notebook_id = ?1, local_dir = ?2 WHERE id = ?3",
            params![notebook_id, local_dir, id],
        )?;
        Ok(())
    }

    pub fn update_subject_progress(&self, s: &Subject) -> Result<()> {
        let conn = self.lock();
        conn.execute(
            "UPDATE subjects SET current_floor = ?1, next_floor_unlock_at = ?2, stability_pct = ?3, last_run_at = ?4 WHERE id = ?5",
            params![s.current_floor, s.next_floor_unlock_at, s.stability_pct, s.last_run_at, s.id],
        )?;
        Ok(())
    }

    pub fn get_profile(&self) -> Result<PlayerProfile> {
        let conn = self.lock();
        conn.query_row(
            "SELECT xp, level, gold, active_curses_json, settings_json FROM player_profile WHERE id = 1",
            [],
            |row| {
                let curses_json: String = row.get(3)?;
                let settings_json: String = row.get(4)?;
                let active_curses: Vec<Curse> = serde_json::from_str(&curses_json).unwrap_or_default();
                let settings: AppSettings = serde_json::from_str(&settings_json).unwrap_or_default();
                Ok(PlayerProfile {
                    xp: row.get(0)?,
                    level: row.get(1)?,
                    gold: row.get(2)?,
                    active_curses,
                    settings,
                })
            },
        )
    }

    pub fn save_profile(&self, profile: &PlayerProfile) -> Result<()> {
        let conn = self.lock();
        let curses_json = serde_json::to_string(&profile.active_curses).unwrap_or_else(|_| "[]".into());
        let settings_json = serde_json::to_string(&profile.settings).unwrap_or_else(|_| "{}".into());
        conn.execute(
            "UPDATE player_profile SET xp = ?1, level = ?2, gold = ?3, active_curses_json = ?4, settings_json = ?5 WHERE id = 1",
            params![profile.xp, profile.level, profile.gold, curses_json, settings_json],
        )?;
        Ok(())
    }

    pub fn list_nemesis(&self, subject_id: Option<&str>) -> Result<Vec<NemesisEnemy>> {
        let conn = self.lock();
        let map_row = |row: &rusqlite::Row<'_>| -> Result<NemesisEnemy> {
            let steps_json: String = row.get(8)?;
            Ok(NemesisEnemy {
                id: row.get(0)?,
                subject_id: row.get(1)?,
                rpg_name: row.get(2)?,
                topic: row.get(3)?,
                prompt_markdown: row.get(4)?,
                latex_display: row.get(5)?,
                sympy_expr: row.get(6)?,
                expected_units: row.get(7)?,
                solution_steps: serde_json::from_str(&steps_json).unwrap_or_default(),
                tier: row.get(9)?,
                losses: row.get(10)?,
                due_at: row.get(11)?,
                defeated_at: row.get(12)?,
            })
        };
        if let Some(sid) = subject_id {
            let mut stmt = conn.prepare(
                "SELECT id, subject_id, rpg_name, topic, prompt_markdown, latex_display, sympy_expr, expected_units, solution_steps_json, tier, losses, due_at, defeated_at
                 FROM nemesis WHERE subject_id = ?1 ORDER BY defeated_at IS NOT NULL, due_at ASC",
            )?;
            let rows = stmt.query_map(params![sid], map_row)?;
            rows.collect()
        } else {
            let mut stmt = conn.prepare(
                "SELECT id, subject_id, rpg_name, topic, prompt_markdown, latex_display, sympy_expr, expected_units, solution_steps_json, tier, losses, due_at, defeated_at
                 FROM nemesis ORDER BY defeated_at IS NOT NULL, due_at ASC",
            )?;
            let rows = stmt.query_map([], map_row)?;
            rows.collect()
        }
    }

    pub fn upsert_nemesis(&self, n: &NemesisEnemy) -> Result<()> {
        let conn = self.lock();
        let steps_json = serde_json::to_string(&n.solution_steps).unwrap_or_else(|_| "[]".into());
        conn.execute(
            "INSERT INTO nemesis (id, subject_id, rpg_name, topic, prompt_markdown, latex_display, sympy_expr, expected_units, solution_steps_json, tier, losses, due_at, defeated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
             ON CONFLICT(id) DO UPDATE SET
               tier = excluded.tier, losses = excluded.losses, due_at = excluded.due_at, defeated_at = excluded.defeated_at",
            params![
                n.id, n.subject_id, n.rpg_name, n.topic, n.prompt_markdown, n.latex_display,
                n.sympy_expr, n.expected_units, steps_json, n.tier, n.losses, n.due_at, n.defeated_at
            ],
        )?;
        Ok(())
    }

    pub fn list_chests(&self, include_opened: bool) -> Result<Vec<Chest>> {
        let conn = self.lock();
        let sql = if include_opened {
            "SELECT id, subject_id, rarity, unlock_at, disarmed, opened_at, reward_summary FROM chests ORDER BY unlock_at ASC"
        } else {
            "SELECT id, subject_id, rarity, unlock_at, disarmed, opened_at, reward_summary FROM chests WHERE opened_at IS NULL ORDER BY unlock_at ASC"
        };
        let mut stmt = conn.prepare(sql)?;
        let rows = stmt.query_map([], |row| {
            let rarity: String = row.get(2)?;
            let disarmed: i64 = row.get(4)?;
            Ok(Chest {
                id: row.get(0)?,
                subject_id: row.get(1)?,
                rarity: ChestRarity::parse(&rarity),
                unlock_at: row.get(3)?,
                disarmed: disarmed != 0,
                opened_at: row.get(5)?,
                reward_summary: row.get(6)?,
            })
        })?;
        rows.collect()
    }

    pub fn upsert_chest(&self, c: &Chest) -> Result<()> {
        let conn = self.lock();
        conn.execute(
            "INSERT INTO chests (id, subject_id, rarity, unlock_at, disarmed, opened_at, reward_summary)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT(id) DO UPDATE SET
               unlock_at = excluded.unlock_at, disarmed = excluded.disarmed, opened_at = excluded.opened_at, reward_summary = excluded.reward_summary",
            params![c.id, c.subject_id, c.rarity.as_str(), c.unlock_at, c.disarmed as i64, c.opened_at, c.reward_summary],
        )?;
        Ok(())
    }
}
