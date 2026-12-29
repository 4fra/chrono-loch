use std::path::PathBuf;

use chrono::Utc;

use crate::ai::prompt_builder::{build_spark_prompt, extract_json_block, GeneratedTask};
use crate::ai::sympy_bridge;
use crate::db::models::{Curse, NemesisEnemy, Room, RoomKind, Run, RunMode, Subject};
use crate::db::v2_models::{LectureMastery, TelemetryEntry};
use crate::db::Database;
use crate::game::{dungeon, relics};
use crate::sources::nlm_client;

pub const PROGRESS_SOURCE_TITLE: &str = "ChronoLoch Progress Log";

pub fn build_progress_markdown(
    subject: &Subject,
    mastery: &[LectureMastery],
    telemetry: &[TelemetryEntry],
    nemesis: &[NemesisEnemy],
    curses: &[Curse],
) -> String {
    let mut md = format!(
        "# ChronoLoch Progress Log — {}\n\nUpdated: {}\nFloor: {}\nStability: {}%\n\n",
        subject.name,
        Utc::now().format("%Y-%m-%d %H:%M UTC"),
        subject.current_floor,
        subject.stability_pct
    );

    md.push_str("## Lecture Mastery\n");
    if mastery.is_empty() {
        md.push_str("- No tracked lectures yet.\n");
    } else {
        for m in mastery.iter().take(12) {
            md.push_str(&format!("- {} ({}%)\n", m.title, m.mastery_pct));
        }
    }

    md.push_str("\n## Recent Attempts (avoid repeating mastered items)\n");
    if telemetry.is_empty() {
        md.push_str("- None yet.\n");
    } else {
        for t in telemetry.iter().take(15) {
            let tag = t.mistake_tag.as_deref().unwrap_or("none");
            md.push_str(&format!("- [{}] {} (mistake: {})\n", t.grade, t.topic, tag));
        }
    }

    md.push_str("\n## Weak Topics / Active Nemesis\n");
    let active_nem: Vec<&NemesisEnemy> = nemesis.iter().filter(|n| n.defeated_at.is_none()).collect();
    if active_nem.is_empty() {
        md.push_str("- None active.\n");
    } else {
        for n in active_nem.iter().take(8) {
            md.push_str(&format!("- {} (Tier {}, losses: {})\n", n.topic, n.tier, n.losses));
        }
    }

    md.push_str("\n## Active Mistake Curses\n");
    if curses.is_empty() {
        md.push_str("- None.\n");
    } else {
        for c in curses {
            md.push_str(&format!("- {} (clean streak {}/3)\n", c.label, c.clean_streak));
        }
    }
    md
}

pub fn build_adaptive_prompt_note(
    mastery: &[LectureMastery],
    telemetry: &[TelemetryEntry],
    nemesis: &[NemesisEnemy],
) -> String {
    let weak: Vec<String> = mastery
        .iter()
        .filter(|m| m.mastery_pct < 60)
        .take(3)
        .map(|m| format!("{} ({}%)", m.title, m.mastery_pct))
        .collect();
    let recent_ok: Vec<String> = telemetry
        .iter()
        .filter(|t| t.grade == "S" || t.grade == "A")
        .take(4)
        .map(|t| t.topic.clone())
        .collect();
    let nem_topics: Vec<String> = nemesis
        .iter()
        .filter(|n| n.defeated_at.is_none())
        .take(3)
        .map(|n| n.topic.clone())
        .collect();

    let mut parts = Vec::new();
    if !weak.is_empty() {
        parts.push(format!("Prioritize weaker sources: {}.", weak.join(", ")));
    }
    if !nem_topics.is_empty() {
        parts.push(format!("Reinforce struggling topics: {}.", nem_topics.join(", ")));
    }
    if !recent_ok.is_empty() {
        parts.push(format!("Avoid repeating recently mastered tasks: {}.", recent_ok.join(", ")));
    }
    parts.join(" ")
}

pub fn sync_subject_progress_to_nlm(db: &Database, subject: &Subject) -> Result<String, String> {
    if subject.notebook_id.trim().is_empty() {
        return Err("No NotebookLM ID configured for this subject.".to_string());
    }
    let mastery = db.list_mastery(&subject.id).map_err(|e| e.to_string())?;
    let telemetry = db.list_recent_telemetry(&subject.id, 20).map_err(|e| e.to_string())?;
    let nemesis = db.list_nemesis(Some(&subject.id)).map_err(|e| e.to_string())?;
    let profile = db.get_profile().map_err(|e| e.to_string())?;
    let md = build_progress_markdown(subject, &mastery, &telemetry, &nemesis, &profile.active_curses);

    // Replace existing progress log sources so NotebookLM always sees fresh state.
    if let Ok(existing) = nlm_client::list_sources(&subject.notebook_id) {
        for s in existing {
            if s.title.trim().eq_ignore_ascii_case(PROGRESS_SOURCE_TITLE) {
                let _ = nlm_client::delete_source(&s.id);
            }
        }
    }
    nlm_client::add_text_source(&subject.notebook_id, PROGRESS_SOURCE_TITLE, &md)?;
    Ok(format!("SYNCED '{PROGRESS_SOURCE_TITLE}' ({}B)", md.len()))
}

pub fn generate_spark_run(
    db: &Database,
    subject: &Subject,
    source_ids: &[String],
    orientation: &str,
    runs_dir: &str,
) -> Result<(Run, Vec<Room>), String> {
    let mastery = db.list_mastery(&subject.id).map_err(|e| e.to_string())?;
    let telemetry = db.list_recent_telemetry(&subject.id, 15).map_err(|e| e.to_string())?;
    let nemesis = db.list_nemesis(Some(&subject.id)).map_err(|e| e.to_string())?;
    let owned_relics = db.list_owned_relics().unwrap_or_default();
    let note = build_adaptive_prompt_note(&mastery, &telemetry, &nemesis);
    let prompt = build_spark_prompt(&subject.name, &note);
    let raw = nlm_client::query_notebook(&subject.notebook_id, source_ids, &prompt, 120)?;
    let block = extract_json_block(&raw)?;
    let mut task: GeneratedTask =
        serde_json::from_str(&block).map_err(|e| format!("invalid spark JSON: {e}"))?;
    if !task.sympy_expr.trim().is_empty() {
        if let Ok(v) = sympy_bridge::validate_expr(&task.sympy_expr) {
            if !v.valid {
                task.prompt_markdown.push_str("\n[WARN: SymPy expression requires Vision/manual check]");
            }
        }
    }

    let run_id = uuid::Uuid::new_v4().to_string();
    let mut room = Room {
        id: uuid::Uuid::new_v4().to_string(),
        run_id: run_id.clone(),
        room_index: 1,
        page_number: 1,
        kind: RoomKind::Spark,
        title: task.title,
        prompt_markdown: task.prompt_markdown,
        latex_display: task.latex_display,
        sympy_expr: task.sympy_expr,
        expected_units: task.expected_units,
        hints: task.hints,
        solution_steps: task.solution_steps,
        crossroads_options: Vec::new(),
        nemesis_id: None,
        time_limit_sec: 60,
        hints_used: 0,
        grade: None,
        status: "pending".to_string(),
        time_spent_sec: 0,
        card_png_path: String::new(),
    };
    let cards_dir = PathBuf::from(runs_dir).join(&run_id).join("cards");
    let png = dungeon::render_room_card_png(&room, 1, &cards_dir)?;
    room.card_png_path = png.to_string_lossy().to_string();

    let hp = relics::starting_hp(&owned_relics, 2);
    let mut run = Run {
        id: run_id,
        subject_id: subject.id.clone(),
        floor_number: subject.current_floor,
        mode: RunMode::Spark,
        xopp_path: String::new(),
        source_ids: source_ids.to_vec(),
        hp_current: hp,
        hp_max: hp,
        combo_score: 0,
        gold_earned: 0,
        xp_earned: 0,
        status: "active".to_string(),
        created_at: Utc::now().to_rfc3339(),
        completed_at: None,
    };
    let rooms = vec![room];
    let xopp = dungeon::rebuild_run_xopp(&run, &rooms, orientation, runs_dir)?;
    run.xopp_path = xopp.to_string_lossy().to_string();
    db.insert_run(&run, &rooms).map_err(|e| e.to_string())?;
    Ok((run, rooms))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_concise_markdown_and_adaptive_note() {
        let subj = Subject {
            id: "math".into(),
            name: "Mathematics".into(),
            notebook_id: "nb".into(),
            local_dir: String::new(),
            current_floor: 2,
            next_floor_unlock_at: None,
            stability_pct: 95,
            last_run_at: None,
        };
        let mastery = vec![LectureMastery {
            source_id: "s1".into(),
            subject_id: "math".into(),
            title: "Lecture 10".into(),
            mastery_pct: 30,
            last_practiced_at: Utc::now().to_rfc3339(),
        }];
        let telemetry = vec![TelemetryEntry {
            id: "t1".into(),
            subject_id: "math".into(),
            topic: "Trig limits".into(),
            grade: "S".into(),
            mistake_tag: None,
            source_ids: vec!["s1".into()],
            recorded_at: Utc::now().to_rfc3339(),
        }];
        let md = build_progress_markdown(&subj, &mastery, &telemetry, &[], &[]);
        assert!(md.contains("Lecture 10 (30%)"));
        assert!(md.contains("[S] Trig limits"));
        let note = build_adaptive_prompt_note(&mastery, &telemetry, &[]);
        assert!(note.contains("Lecture 10"));
        assert!(note.contains("Trig limits"));
    }
}
