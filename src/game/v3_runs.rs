use std::path::PathBuf;

use chrono::Utc;
use serde::Deserialize;

use crate::ai::prompt_builder::{extract_json_block, GeneratedTask};
use crate::db::models::{Room, RoomKind, Run, RunMode, Subject};
use crate::db::v3_models::RunPactState;
use crate::db::Database;
use crate::game::dungeon::{rebuild_run_xopp, render_room_card_png, task_to_room, validate_task_expr};
use crate::game::{pacts, relics};
use crate::sources::nlm_client;

pub const EXAM_TOTAL_TIME_SEC: i64 = 2700;

#[derive(Debug, Deserialize)]
struct MultiTaskPayload {
    tasks: Vec<GeneratedTask>,
}

pub fn apply_pacts_to_generated_run(
    db: &Database,
    run: &mut Run,
    rooms: &mut [Room],
    active_pacts: &[String],
) {
    if active_pacts.is_empty() {
        return;
    }
    let hp = pacts::apply_pact_hp(run.hp_max, active_pacts);
    run.hp_max = hp;
    run.hp_current = run.hp_current.min(hp).max(1);
    let _ = db.update_run(run);

    if pacts::has_pact(active_pacts, "half_timer") {
        for r in rooms.iter_mut() {
            r.time_limit_sec = pacts::apply_pact_time_limit(r.time_limit_sec, active_pacts);
            let _ = db.update_room(r);
        }
    }

    let (xp_mult, gold_mult) = pacts::compute_multipliers(active_pacts);
    let _ = db.upsert_run_pacts(&RunPactState {
        run_id: run.id.clone(),
        pacts: active_pacts.to_vec(),
        xp_mult,
        gold_mult,
    });
}

fn task_list_prompt(subject_name: &str, count: usize, kind_str: &str, directive: &str, per_sec: i64) -> String {
    format!(
        r#"Generate exactly {count} problems for "{subject_name}" strictly from the selected sources.
{directive}
Write all text in clear English. Return ONLY pure JSON:
{{
  "tasks": [
    {{
      "kind": "{kind_str}",
      "title": "...",
      "prompt_markdown": "...",
      "latex_display": "...",
      "sympy_expr": "...",
      "expected_units": "",
      "hints": ["...", "...", "..."],
      "solution_steps": ["...", "..."],
      "time_limit_sec": {per_sec}
    }}
  ]
}}
Rules: sympy_expr must be SymPy-parseable (no '=', no units). Use $...$ for inline math."#
    )
}

struct MultiRoomRunSpec<'a> {
    subject: &'a Subject,
    source_ids: &'a [String],
    mode: RunMode,
    kind: RoomKind,
    tasks: Vec<GeneratedTask>,
    stored_pacts: Vec<String>,
    per_room_override: Option<i64>,
    orientation: &'a str,
    runs_dir: &'a str,
}

fn build_multi_room_run(db: &Database, spec: MultiRoomRunSpec<'_>) -> Result<(Run, Vec<Room>), String> {
    let run_id = uuid::Uuid::new_v4().to_string();
    let cards_dir = PathBuf::from(spec.runs_dir).join(&run_id).join("cards");
    let total = spec.tasks.len();
    let mut rooms = Vec::with_capacity(total);
    for (i, mut t) in spec.tasks.into_iter().enumerate() {
        validate_task_expr(&mut t);
        let mut r = task_to_room(&run_id, (i + 1) as i64, spec.kind, t);
        r.time_limit_sec = spec
            .per_room_override
            .unwrap_or_else(|| pacts::apply_pact_time_limit(r.time_limit_sec, &spec.stored_pacts));
        let png = render_room_card_png(&r, total, &cards_dir)?;
        r.card_png_path = png.to_string_lossy().to_string();
        rooms.push(r);
    }

    let base_hp = relics::starting_hp(&db.list_owned_relics().unwrap_or_default(), 3);
    let hp = pacts::apply_pact_hp(base_hp, &spec.stored_pacts);
    let mut run = Run {
        id: run_id.clone(),
        subject_id: spec.subject.id.clone(),
        floor_number: spec.subject.current_floor,
        mode: spec.mode,
        xopp_path: String::new(),
        source_ids: spec.source_ids.to_vec(),
        hp_current: hp,
        hp_max: hp,
        combo_score: 0,
        gold_earned: 0,
        xp_earned: 0,
        status: "active".to_string(),
        created_at: Utc::now().to_rfc3339(),
        completed_at: None,
    };
    let xopp_path = rebuild_run_xopp(&run, &rooms, spec.orientation, spec.runs_dir)?;
    run.xopp_path = xopp_path.to_string_lossy().to_string();
    db.insert_run(&run, &rooms).map_err(|e| e.to_string())?;
    if !spec.stored_pacts.is_empty() {
        let (xp_mult, gold_mult) = pacts::compute_multipliers(&spec.stored_pacts);
        let _ = db.upsert_run_pacts(&RunPactState {
            run_id,
            pacts: spec.stored_pacts,
            xp_mult,
            gold_mult,
        });
    }
    Ok((run, rooms))
}

pub fn generate_drill_run(
    db: &Database,
    subject: &Subject,
    source_ids: &[String],
    weak_focus: &str,
    active_pacts: &[String],
    orientation: &str,
    runs_dir: &str,
) -> Result<(Run, Vec<Room>), String> {
    let directive = format!(
        "This is a 3-problem DRILL targeting the student's weakest area: '{weak_focus}'. Escalate difficulty from 1 to 3."
    );
    let prompt = task_list_prompt(&subject.name, 3, "drill", &directive, 240);
    let raw = nlm_client::query_notebook(&subject.notebook_id, source_ids, &prompt, 150)?;
    let block = extract_json_block(&raw)?;
    let payload: MultiTaskPayload =
        serde_json::from_str(&block).map_err(|e| format!("invalid drill JSON: {e}"))?;
    let tasks: Vec<GeneratedTask> = payload.tasks.into_iter().take(3).collect();
    if tasks.is_empty() {
        return Err("NotebookLM returned 0 drill tasks".into());
    }
    build_multi_room_run(
        db,
        MultiRoomRunSpec {
            subject, source_ids, mode: RunMode::Drill, kind: RoomKind::Drill,
            tasks, stored_pacts: active_pacts.to_vec(), per_room_override: None,
            orientation, runs_dir,
        },
    )
}

pub fn generate_exam_run(
    db: &Database,
    subject: &Subject,
    source_ids: &[String],
    active_pacts: &[String],
    orientation: &str,
    runs_dir: &str,
) -> Result<(Run, Vec<Room>), String> {
    let directive = "This is a 6-problem EXAM BOSS simulating a comprehensive midterm across the selected lectures.";
    let prompt = task_list_prompt(&subject.name, 6, "exam", directive, 450);
    let raw = nlm_client::query_notebook(&subject.notebook_id, source_ids, &prompt, 210)?;
    let block = extract_json_block(&raw)?;
    let payload: MultiTaskPayload =
        serde_json::from_str(&block).map_err(|e| format!("invalid exam JSON: {e}"))?;
    let tasks: Vec<GeneratedTask> = payload.tasks.into_iter().take(6).collect();
    if tasks.is_empty() {
        return Err("NotebookLM returned 0 exam tasks".into());
    }
    let mut stored = active_pacts.to_vec();
    if !pacts::has_pact(&stored, "no_hints") {
        stored.push("no_hints".to_string());
    }
    build_multi_room_run(
        db,
        MultiRoomRunSpec {
            subject, source_ids, mode: RunMode::Exam, kind: RoomKind::Exam,
            tasks, stored_pacts: stored, per_room_override: Some(450),
            orientation, runs_dir,
        },
    )
}

pub fn reroll_room_task(
    subject: &Subject,
    source_ids: &[String],
    old_room: &Room,
    active_pacts: &[String],
) -> Result<GeneratedTask, String> {
    let prompt = format!(
        r#"Generate ONE replacement problem for "{}" strictly from the selected sources.
Do NOT repeat this task title: "{}".
Write all text in clear English. Return ONLY pure JSON:
{{
  "kind": "{}",
  "title": "...",
  "prompt_markdown": "...",
  "latex_display": "...",
  "sympy_expr": "...",
  "expected_units": "",
  "hints": ["...", "...", "..."],
  "solution_steps": ["...", "..."],
  "time_limit_sec": {}
}}"#,
        subject.name,
        old_room.title,
        old_room.kind.as_str(),
        old_room.time_limit_sec
    );
    let raw = nlm_client::query_notebook(&subject.notebook_id, source_ids, &prompt, 120)?;
    let block = extract_json_block(&raw)?;
    let mut task: GeneratedTask =
        serde_json::from_str(&block).map_err(|e| format!("invalid reroll JSON: {e}"))?;
    validate_task_expr(&mut task);
    task.time_limit_sec = pacts::apply_pact_time_limit(task.time_limit_sec.max(120), active_pacts);
    Ok(task)
}
