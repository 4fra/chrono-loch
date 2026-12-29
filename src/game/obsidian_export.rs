use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use chrono::Utc;

use crate::db::models::{Room, RoomKind, Run};
use crate::db::v2_models::DebriefSummary;

fn slugify(raw: &str) -> String {
    let mut out = String::new();
    let mut prev_dash = false;
    for ch in raw.to_lowercase().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch);
            prev_dash = false;
        } else if !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
        if out.len() >= 48 {
            break;
        }
    }
    out.trim_matches('-').to_string()
}

pub fn export_run_to_obsidian(
    vault_dir: &str,
    subject_name: &str,
    run: &Run,
    rooms: &[Room],
    debrief: &DebriefSummary,
) -> Result<String, String> {
    if vault_dir.trim().is_empty() {
        return Ok("OFF (set Obsidian dir in CFG)".to_string());
    }
    let vault = Path::new(vault_dir.trim());
    if !vault.exists() {
        return Err(format!("Obsidian dir not found: {}", vault.display()));
    }
    let root = vault.join("ChronoLoch");
    let notes_dir = root.join("notes");
    let assets_dir = root.join("assets");
    fs::create_dir_all(&notes_dir).map_err(|e| format!("create notes dir: {e}"))?;
    fs::create_dir_all(&assets_dir).map_err(|e| format!("create assets dir: {e}"))?;

    let date = Utc::now().format("%Y-%m-%d").to_string();
    let log_path = root.join("run-log.md");
    if !log_path.exists() {
        fs::write(
            &log_path,
            "# ChronoLoch Run Log\n\n| Date | Subject | Mode | Cleared | XP | Gold | Mult |\n| :--- | :--- | :--- | :--- | ---: | ---: | ---: |\n",
        )
        .map_err(|e| format!("init run-log: {e}"))?;
    }
    let row = format!(
        "| {date} | {subject_name} | {} | {}/{} | +{} | +{} | x{:.2} |\n",
        run.mode.as_str(),
        debrief.rooms_cleared,
        debrief.total_rooms,
        debrief.final_xp,
        debrief.final_gold,
        debrief.multiplier
    );
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log_path)
        .and_then(|mut f| f.write_all(row.as_bytes()))
        .map_err(|e| format!("append run-log: {e}"))?;

    let run_exports_dir = PathBuf::from(&run.xopp_path)
        .parent()
        .map(|p| p.join("exports"));
    let mut exported_notes = 0usize;

    for r in rooms {
        let should_export = r.status == "retreated"
            || r.grade.as_deref() == Some("FAIL")
            || matches!(r.kind, RoomKind::Nemesis | RoomKind::Boss | RoomKind::Exam);
        if !should_export {
            continue;
        }
        let slug = slugify(&r.title);
        let file_name = format!("{date}-{}-{}.md", if slug.is_empty() { "room" } else { &slug }, r.room_index);
        let note_path = notes_dir.join(file_name);

        let mut img_embed = String::new();
        if let Some(ref exp_dir) = run_exports_dir {
            let src_png = exp_dir.join(format!("page_{}.png", r.page_number));
            if src_png.exists() {
                let asset_name = format!("{date}-p{}-{}.png", r.page_number, run.id.chars().take(6).collect::<String>());
                let dst = assets_dir.join(&asset_name);
                if fs::copy(&src_png, &dst).is_ok() {
                    img_embed = format!("\n## Handwriting\n![[{asset_name}]]\n");
                }
            }
        }

        let steps_md = if r.solution_steps.is_empty() {
            "- (no solution steps recorded)".to_string()
        } else {
            r.solution_steps
                .iter()
                .enumerate()
                .map(|(i, s)| format!("{}. {s}", i + 1))
                .collect::<Vec<_>>()
                .join("\n")
        };

        let latex_block = if r.latex_display.trim().is_empty() {
            String::new()
        } else {
            format!("\n$$\n{}\n$$\n", r.latex_display.trim())
        };

        let content = format!(
            "---\ntags: [chronoloch, {}, {}]\ndate: {date}\ngrade: {}\n---\n\n# {}\n\n{}\n{latex_block}{img_embed}\n## Solution Steps\n{steps_md}\n",
            subject_name.to_lowercase().replace(' ', "-"),
            r.kind.as_str(),
            r.grade.as_deref().unwrap_or(&r.status),
            r.title,
            r.prompt_markdown
        );
        fs::write(&note_path, content).map_err(|e| format!("write note: {e}"))?;
        exported_notes += 1;
    }

    Ok(format!("EXPORTED ({exported_notes} note(s) + run-log.md)"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::models::RunMode;

    #[test]
    fn exports_run_log_and_boss_note_to_temp_vault() {
        let dir = std::env::temp_dir().join(format!("chronoloch-exp-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let run = Run {
            id: "abcdef123456".into(),
            subject_id: "math".into(),
            floor_number: 1,
            mode: RunMode::Campaign,
            xopp_path: dir.join("run.xopp").to_string_lossy().into(),
            source_ids: vec![],
            hp_current: 2,
            hp_max: 3,
            combo_score: 1,
            gold_earned: 50,
            xp_earned: 100,
            status: "completed".into(),
            created_at: "2026-12-29T10:00:00Z".into(),
            completed_at: None,
        };
        let rooms = vec![Room {
            id: "r1".into(),
            run_id: run.id.clone(),
            room_index: 4,
            page_number: 4,
            kind: RoomKind::Boss,
            title: "Eigenvalue Citadel".into(),
            prompt_markdown: "Find eigenvalues.".into(),
            latex_display: "A = \\begin{matrix}1&0\\\\0&2\\end{matrix}".into(),
            sympy_expr: "2".into(),
            expected_units: "".into(),
            hints: vec![],
            solution_steps: vec!["Compute det(A - lambda I) = 0".into()],
            crossroads_options: vec![],
            nemesis_id: None,
            time_limit_sec: 600,
            hints_used: 0,
            grade: Some("S".into()),
            status: "cleared".into(),
            time_spent_sec: 200,
            card_png_path: "".into(),
        }];
        let debrief = DebriefSummary {
            subject_name: "Mathematics".into(),
            mode_label: "campaign".into(),
            rooms_cleared: 1,
            total_rooms: 1,
            base_xp: 100,
            base_gold: 50,
            multiplier: 1.25,
            final_xp: 125,
            final_gold: 62,
            shield_broken: false,
            leveled_up: false,
            new_level: 2,
            dropped_chest: None,
            gate_lock_hours: None,
            nlm_sync_note: "OK".into(),
            obsidian_export_note: String::new(),
            pact_summary: "NONE".into(),
            streak_days: 1,
        };
        let res = export_run_to_obsidian(&dir.to_string_lossy(), "Mathematics", &run, &rooms, &debrief).unwrap();
        assert!(res.contains("1 note(s)"));
        assert!(dir.join("ChronoLoch/run-log.md").exists());
        let notes: Vec<_> = fs::read_dir(dir.join("ChronoLoch/notes")).unwrap().collect();
        assert_eq!(notes.len(), 1);
        let _ = fs::remove_dir_all(&dir);
    }
}
