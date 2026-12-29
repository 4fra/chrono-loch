use rusqlite::{params, OptionalExtension, Result};

use super::v2_models::{DailyBounty, LectureMastery, RunBag, TelemetryEntry};
use super::Database;

impl Database {
    pub fn list_mastery(&self, subject_id: &str) -> Result<Vec<LectureMastery>> {
        let conn = self.lock();
        let mut stmt = conn.prepare(
            "SELECT source_id, subject_id, title, mastery_pct, last_practiced_at
             FROM lecture_mastery WHERE subject_id = ?1 ORDER BY last_practiced_at DESC",
        )?;
        let rows = stmt.query_map(params![subject_id], |r| {
            Ok(LectureMastery {
                source_id: r.get(0)?,
                subject_id: r.get(1)?,
                title: r.get(2)?,
                mastery_pct: r.get(3)?,
                last_practiced_at: r.get(4)?,
            })
        })?;
        rows.collect()
    }

    pub fn upsert_mastery(&self, m: &LectureMastery) -> Result<()> {
        let conn = self.lock();
        conn.execute(
            "INSERT INTO lecture_mastery (source_id, subject_id, title, mastery_pct, last_practiced_at)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(source_id) DO UPDATE SET
               title = excluded.title, mastery_pct = excluded.mastery_pct, last_practiced_at = excluded.last_practiced_at",
            params![m.source_id, m.subject_id, m.title, m.mastery_pct.clamp(0, 100), m.last_practiced_at],
        )?;
        Ok(())
    }

    pub fn list_bounties_for_date(&self, date_utc: &str) -> Result<Vec<DailyBounty>> {
        let conn = self.lock();
        let mut stmt = conn.prepare(
            "SELECT id, date_utc, kind, label, progress, target, reward_xp, reward_gold, reward_chest, claimed
             FROM daily_bounties WHERE date_utc = ?1 ORDER BY id ASC",
        )?;
        let rows = stmt.query_map(params![date_utc], |r| {
            let claimed: i64 = r.get(9)?;
            Ok(DailyBounty {
                id: r.get(0)?,
                date_utc: r.get(1)?,
                kind: r.get(2)?,
                label: r.get(3)?,
                progress: r.get(4)?,
                target: r.get(5)?,
                reward_xp: r.get(6)?,
                reward_gold: r.get(7)?,
                reward_chest: r.get(8)?,
                claimed: claimed != 0,
            })
        })?;
        rows.collect()
    }

    pub fn upsert_bounty(&self, b: &DailyBounty) -> Result<()> {
        let conn = self.lock();
        conn.execute(
            "INSERT INTO daily_bounties (id, date_utc, kind, label, progress, target, reward_xp, reward_gold, reward_chest, claimed)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
             ON CONFLICT(id) DO UPDATE SET progress = excluded.progress, claimed = excluded.claimed",
            params![b.id, b.date_utc, b.kind, b.label, b.progress, b.target, b.reward_xp, b.reward_gold, b.reward_chest, b.claimed as i64],
        )?;
        Ok(())
    }

    pub fn list_owned_relics(&self) -> Result<Vec<(String, bool)>> {
        let conn = self.lock();
        let mut stmt = conn.prepare("SELECT relic_id, equipped FROM player_relics ORDER BY relic_id ASC")?;
        let rows = stmt.query_map([], |r| {
            let eq: i64 = r.get(1)?;
            Ok((r.get(0)?, eq != 0))
        })?;
        rows.collect()
    }

    pub fn upsert_relic(&self, relic_id: &str, equipped: bool) -> Result<()> {
        let conn = self.lock();
        conn.execute(
            "INSERT INTO player_relics (relic_id, equipped) VALUES (?1, ?2)
             ON CONFLICT(relic_id) DO UPDATE SET equipped = excluded.equipped",
            params![relic_id, equipped as i64],
        )?;
        Ok(())
    }

    pub fn get_run_bag(&self, run_id: &str) -> Result<Option<RunBag>> {
        let conn = self.lock();
        conn.query_row(
            "SELECT run_id, base_xp, base_gold, multiplier, cashed_out FROM run_bags WHERE run_id = ?1",
            params![run_id],
            |r| {
                let co: i64 = r.get(4)?;
                Ok(RunBag {
                    run_id: r.get(0)?,
                    base_xp: r.get(1)?,
                    base_gold: r.get(2)?,
                    multiplier: r.get(3)?,
                    cashed_out: co != 0,
                })
            },
        )
        .optional()
    }

    pub fn upsert_run_bag(&self, bag: &RunBag) -> Result<()> {
        let conn = self.lock();
        conn.execute(
            "INSERT INTO run_bags (run_id, base_xp, base_gold, multiplier, cashed_out)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(run_id) DO UPDATE SET
               base_xp = excluded.base_xp, base_gold = excluded.base_gold,
               multiplier = excluded.multiplier, cashed_out = excluded.cashed_out",
            params![bag.run_id, bag.base_xp, bag.base_gold, bag.multiplier, bag.cashed_out as i64],
        )?;
        Ok(())
    }

    pub fn insert_telemetry(&self, entry: &TelemetryEntry) -> Result<()> {
        let conn = self.lock();
        let srcs = serde_json::to_string(&entry.source_ids).unwrap_or_else(|_| "[]".into());
        conn.execute(
            "INSERT INTO run_telemetry (id, subject_id, topic, grade, mistake_tag, source_ids_json, recorded_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![entry.id, entry.subject_id, entry.topic, entry.grade, entry.mistake_tag, srcs, entry.recorded_at],
        )?;
        Ok(())
    }

    pub fn list_recent_telemetry(&self, subject_id: &str, limit: usize) -> Result<Vec<TelemetryEntry>> {
        let conn = self.lock();
        let mut stmt = conn.prepare(
            "SELECT id, subject_id, topic, grade, mistake_tag, source_ids_json, recorded_at
             FROM run_telemetry WHERE subject_id = ?1 ORDER BY recorded_at DESC LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![subject_id, limit as i64], |r| {
            let srcs: String = r.get(5)?;
            Ok(TelemetryEntry {
                id: r.get(0)?,
                subject_id: r.get(1)?,
                topic: r.get(2)?,
                grade: r.get(3)?,
                mistake_tag: r.get(4)?,
                source_ids: serde_json::from_str(&srcs).unwrap_or_default(),
                recorded_at: r.get(6)?,
            })
        })?;
        rows.collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn persists_v2_mastery_bounties_relics_bags_and_telemetry() {
        let db = Database::open_in_memory().unwrap();
        db.upsert_mastery(&LectureMastery {
            source_id: "s1".into(),
            subject_id: "math".into(),
            title: "Lecture 11".into(),
            mastery_pct: 65,
            last_practiced_at: "2026-12-29T12:00:00Z".into(),
        })
        .unwrap();
        assert_eq!(db.list_mastery("math").unwrap()[0].mastery_pct, 65);

        db.upsert_relic("chronometer", true).unwrap();
        assert_eq!(db.list_owned_relics().unwrap(), vec![("chronometer".into(), true)]);

        db.upsert_run_bag(&RunBag {
            run_id: "r1".into(),
            base_xp: 80,
            base_gold: 40,
            multiplier: 1.25,
            cashed_out: false,
        })
        .unwrap();
        assert_eq!(db.get_run_bag("r1").unwrap().unwrap().base_xp, 80);

        db.insert_telemetry(&TelemetryEntry {
            id: "t1".into(),
            subject_id: "math".into(),
            topic: "Limits".into(),
            grade: "S".into(),
            mistake_tag: None,
            source_ids: vec!["s1".into()],
            recorded_at: "2026-12-29T12:00:00Z".into(),
        })
        .unwrap();
        assert_eq!(db.list_recent_telemetry("math", 10).unwrap().len(), 1);
    }
}
