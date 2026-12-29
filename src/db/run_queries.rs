use rusqlite::{params, OptionalExtension, Result};

use super::models::{CrossroadsOption, Room, RoomKind, Run, RunMode};
use super::Database;

impl Database {
    pub fn insert_run(&self, run: &Run, rooms: &[Room]) -> Result<()> {
        let mut conn = self.lock();
        let tx = conn.transaction()?;
        let src_json = serde_json::to_string(&run.source_ids).unwrap_or_else(|_| "[]".into());
        tx.execute(
            "INSERT INTO runs (id, subject_id, floor_number, mode, xopp_path, source_ids_json, hp_current, hp_max, combo_score, gold_earned, xp_earned, status, created_at, completed_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
            params![
                run.id, run.subject_id, run.floor_number, run.mode.as_str(), run.xopp_path,
                src_json, run.hp_current, run.hp_max, run.combo_score, run.gold_earned,
                run.xp_earned, run.status, run.created_at, run.completed_at
            ],
        )?;
        for r in rooms {
            let hints = serde_json::to_string(&r.hints).unwrap_or_else(|_| "[]".into());
            let steps = serde_json::to_string(&r.solution_steps).unwrap_or_else(|_| "[]".into());
            let cross = serde_json::to_string(&r.crossroads_options).unwrap_or_else(|_| "[]".into());
            tx.execute(
                "INSERT INTO rooms (id, run_id, room_index, page_number, kind, title, prompt_markdown, latex_display, sympy_expr, expected_units, hints_json, solution_steps_json, crossroads_json, nemesis_id, time_limit_sec, hints_used, grade, status, time_spent_sec, card_png_path)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20)",
                params![
                    r.id, r.run_id, r.room_index, r.page_number, r.kind.as_str(), r.title,
                    r.prompt_markdown, r.latex_display, r.sympy_expr, r.expected_units, hints,
                    steps, cross, r.nemesis_id, r.time_limit_sec, r.hints_used, r.grade,
                    r.status, r.time_spent_sec, r.card_png_path
                ],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn update_run(&self, run: &Run) -> Result<()> {
        let conn = self.lock();
        conn.execute(
            "UPDATE runs SET hp_current = ?1, combo_score = ?2, gold_earned = ?3, xp_earned = ?4, status = ?5, completed_at = ?6, xopp_path = ?7 WHERE id = ?8",
            params![run.hp_current, run.combo_score, run.gold_earned, run.xp_earned, run.status, run.completed_at, run.xopp_path, run.id],
        )?;
        Ok(())
    }

    pub fn update_room(&self, r: &Room) -> Result<()> {
        let conn = self.lock();
        let hints = serde_json::to_string(&r.hints).unwrap_or_else(|_| "[]".into());
        let steps = serde_json::to_string(&r.solution_steps).unwrap_or_else(|_| "[]".into());
        let cross = serde_json::to_string(&r.crossroads_options).unwrap_or_else(|_| "[]".into());
        conn.execute(
            "UPDATE rooms SET kind = ?1, title = ?2, prompt_markdown = ?3, latex_display = ?4, sympy_expr = ?5, expected_units = ?6, hints_json = ?7, solution_steps_json = ?8, crossroads_json = ?9, time_limit_sec = ?10, hints_used = ?11, grade = ?12, status = ?13, time_spent_sec = ?14, card_png_path = ?15 WHERE id = ?16",
            params![
                r.kind.as_str(), r.title, r.prompt_markdown, r.latex_display, r.sympy_expr,
                r.expected_units, hints, steps, cross, r.time_limit_sec, r.hints_used, r.grade,
                r.status, r.time_spent_sec, r.card_png_path, r.id
            ],
        )?;
        Ok(())
    }

    pub fn get_active_run(&self) -> Result<Option<(Run, Vec<Room>)>> {
        let conn = self.lock();
        let run = conn
            .query_row(
                "SELECT id, subject_id, floor_number, mode, xopp_path, source_ids_json, hp_current, hp_max, combo_score, gold_earned, xp_earned, status, created_at, completed_at
                 FROM runs WHERE status = 'active' ORDER BY created_at DESC LIMIT 1",
                [],
                |row| {
                    let mode: String = row.get(3)?;
                    let src_json: String = row.get(5)?;
                    Ok(Run {
                        id: row.get(0)?,
                        subject_id: row.get(1)?,
                        floor_number: row.get(2)?,
                        mode: RunMode::parse(&mode),
                        xopp_path: row.get(4)?,
                        source_ids: serde_json::from_str(&src_json).unwrap_or_default(),
                        hp_current: row.get(6)?,
                        hp_max: row.get(7)?,
                        combo_score: row.get(8)?,
                        gold_earned: row.get(9)?,
                        xp_earned: row.get(10)?,
                        status: row.get(11)?,
                        created_at: row.get(12)?,
                        completed_at: row.get(13)?,
                    })
                },
            )
            .optional()?;
        drop(conn);
        let Some(run) = run else {
            return Ok(None);
        };
        let rooms = self.list_rooms(&run.id)?;
        Ok(Some((run, rooms)))
    }

    pub fn list_rooms(&self, run_id: &str) -> Result<Vec<Room>> {
        let conn = self.lock();
        let mut stmt = conn.prepare(
            "SELECT id, run_id, room_index, page_number, kind, title, prompt_markdown, latex_display, sympy_expr, expected_units, hints_json, solution_steps_json, crossroads_json, nemesis_id, time_limit_sec, hints_used, grade, status, time_spent_sec, card_png_path
             FROM rooms WHERE run_id = ?1 ORDER BY room_index ASC",
        )?;
        let rows = stmt.query_map(params![run_id], |row| {
            let kind: String = row.get(4)?;
            let hints: String = row.get(10)?;
            let steps: String = row.get(11)?;
            let cross: String = row.get(12)?;
            let options: Vec<CrossroadsOption> = serde_json::from_str(&cross).unwrap_or_default();
            Ok(Room {
                id: row.get(0)?,
                run_id: row.get(1)?,
                room_index: row.get(2)?,
                page_number: row.get(3)?,
                kind: RoomKind::parse(&kind),
                title: row.get(5)?,
                prompt_markdown: row.get(6)?,
                latex_display: row.get(7)?,
                sympy_expr: row.get(8)?,
                expected_units: row.get(9)?,
                hints: serde_json::from_str(&hints).unwrap_or_default(),
                solution_steps: serde_json::from_str(&steps).unwrap_or_default(),
                crossroads_options: options,
                nemesis_id: row.get(13)?,
                time_limit_sec: row.get(14)?,
                hints_used: row.get(15)?,
                grade: row.get(16)?,
                status: row.get(17)?,
                time_spent_sec: row.get(18)?,
                card_png_path: row.get(19)?,
            })
        })?;
        rows.collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seeds_subjects_and_persists_run() {
        let db = Database::open_in_memory().unwrap();
        let subjects = db.list_subjects().unwrap();
        assert_eq!(subjects.len(), 2);
        assert_eq!(subjects[0].id, "fizyka");
        assert_eq!(subjects[1].id, "matematyka");

        let run = Run {
            id: "r1".into(),
            subject_id: "matematyka".into(),
            floor_number: 1,
            mode: RunMode::Campaign,
            xopp_path: "/tmp/test.xopp".into(),
            source_ids: vec!["s1".into()],
            hp_current: 3,
            hp_max: 3,
            combo_score: 0,
            gold_earned: 0,
            xp_earned: 0,
            status: "active".into(),
            created_at: "2026-12-29T12:00:00Z".into(),
            completed_at: None,
        };
        let room = Room {
            id: "rm1".into(),
            run_id: "r1".into(),
            room_index: 1,
            page_number: 1,
            kind: RoomKind::Warmup,
            title: "Test".into(),
            prompt_markdown: "Oblicz 2+2".into(),
            latex_display: "2+2".into(),
            sympy_expr: "4".into(),
            expected_units: String::new(),
            hints: vec!["Dodaj".into()],
            solution_steps: vec!["4".into()],
            crossroads_options: vec![],
            nemesis_id: None,
            time_limit_sec: 180,
            hints_used: 0,
            grade: None,
            status: "pending".into(),
            time_spent_sec: 0,
            card_png_path: String::new(),
        };
        db.insert_run(&run, &[room]).unwrap();
        let loaded = db.get_active_run().unwrap().unwrap();
        assert_eq!(loaded.0.id, "r1");
        assert_eq!(loaded.1.len(), 1);
    }
}
