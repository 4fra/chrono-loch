use rusqlite::{params, OptionalExtension, Result};

use super::v3_models::{PlayerStreak, RunPactState};
use super::Database;

impl Database {
    pub fn list_consumables(&self) -> Result<Vec<(String, i64)>> {
        let conn = self.lock();
        let mut stmt = conn.prepare(
            "SELECT item_id, quantity FROM player_consumables ORDER BY item_id ASC",
        )?;
        let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        rows.collect()
    }

    pub fn adjust_consumable(&self, item_id: &str, delta: i64) -> Result<i64> {
        let conn = self.lock();
        let current: i64 = conn
            .query_row(
                "SELECT quantity FROM player_consumables WHERE item_id = ?1",
                params![item_id],
                |r| r.get(0),
            )
            .optional()?
            .unwrap_or(0);
        let next = (current + delta).max(0);
        conn.execute(
            "INSERT INTO player_consumables (item_id, quantity) VALUES (?1, ?2)
             ON CONFLICT(item_id) DO UPDATE SET quantity = excluded.quantity",
            params![item_id, next],
        )?;
        Ok(next)
    }

    pub fn get_streak(&self) -> Result<PlayerStreak> {
        let conn = self.lock();
        conn.query_row(
            "SELECT current_days, longest_days, last_active_date, freezes_owned
             FROM player_streak WHERE id = 1",
            [],
            |r| {
                Ok(PlayerStreak {
                    current_days: r.get(0)?,
                    longest_days: r.get(1)?,
                    last_active_date: r.get(2)?,
                    freezes_owned: r.get(3)?,
                })
            },
        )
        .optional()
        .map(|o| o.unwrap_or_default())
    }

    pub fn save_streak(&self, s: &PlayerStreak) -> Result<()> {
        let conn = self.lock();
        conn.execute(
            "INSERT INTO player_streak (id, current_days, longest_days, last_active_date, freezes_owned)
             VALUES (1, ?1, ?2, ?3, ?4)
             ON CONFLICT(id) DO UPDATE SET
               current_days = excluded.current_days,
               longest_days = excluded.longest_days,
               last_active_date = excluded.last_active_date,
               freezes_owned = excluded.freezes_owned",
            params![s.current_days, s.longest_days, s.last_active_date, s.freezes_owned],
        )?;
        Ok(())
    }

    pub fn get_run_pacts(&self, run_id: &str) -> Result<Option<RunPactState>> {
        let conn = self.lock();
        conn.query_row(
            "SELECT run_id, pacts_json, xp_mult, gold_mult FROM run_pacts WHERE run_id = ?1",
            params![run_id],
            |r| {
                let raw: String = r.get(1)?;
                Ok(RunPactState {
                    run_id: r.get(0)?,
                    pacts: serde_json::from_str(&raw).unwrap_or_default(),
                    xp_mult: r.get(2)?,
                    gold_mult: r.get(3)?,
                })
            },
        )
        .optional()
    }

    pub fn upsert_run_pacts(&self, p: &RunPactState) -> Result<()> {
        let conn = self.lock();
        let raw = serde_json::to_string(&p.pacts).unwrap_or_else(|_| "[]".into());
        conn.execute(
            "INSERT INTO run_pacts (run_id, pacts_json, xp_mult, gold_mult)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(run_id) DO UPDATE SET
               pacts_json = excluded.pacts_json,
               xp_mult = excluded.xp_mult,
               gold_mult = excluded.gold_mult",
            params![p.run_id, raw, p.xp_mult, p.gold_mult],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn persists_v3_consumables_streak_and_pacts() {
        let db = Database::open_in_memory().unwrap();
        assert_eq!(db.adjust_consumable("time_freeze", 2).unwrap(), 2);
        assert_eq!(db.adjust_consumable("time_freeze", -5).unwrap(), 0);
        assert_eq!(db.list_consumables().unwrap(), vec![("time_freeze".into(), 0)]);

        let s = PlayerStreak {
            current_days: 4,
            longest_days: 7,
            last_active_date: Some("2026-12-29".into()),
            freezes_owned: 1,
        };
        db.save_streak(&s).unwrap();
        assert_eq!(db.get_streak().unwrap(), s);

        let p = RunPactState {
            run_id: "r42".into(),
            pacts: vec!["no_hints".into(), "half_timer".into()],
            xp_mult: 1.35,
            gold_mult: 1.25,
        };
        db.upsert_run_pacts(&p).unwrap();
        assert_eq!(db.get_run_pacts("r42").unwrap().unwrap(), p);
    }
}
