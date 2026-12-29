use std::path::{Path, PathBuf};

use chrono::Utc;

use crate::ai::prompt_builder::{
    build_disarm_prompt, build_run_prompt, extract_json_block, parse_kind, GeneratedRunPayload,
    GeneratedTask,
};
use crate::ai::sympy_bridge::{self, CardRenderRequest};
use crate::db::models::{
    CrossroadsOption, NemesisEnemy, Room, RoomKind, Run, RunMode, Subject,
};
use crate::db::Database;
use crate::game::nemesis::pick_due_nemesis;
use crate::sources::nlm_client;
use crate::xopp::builder::{self, XoppOrientation, XoppPageSpec};

fn fmt_limit(sec: i64) -> String { format!("LIMIT {:02}:{:02}", sec / 60, sec % 60) }

pub(crate) fn validate_task_expr(task: &mut GeneratedTask) {
    if task.sympy_expr.trim().is_empty() { return; }
    if let Ok(res) = sympy_bridge::validate_expr(&task.sympy_expr) {
        if !res.valid {
            task.prompt_markdown.push_str("\n[WARN: SymPy expression requires manual or Vision verification]");
        }
    }
}

pub fn render_room_card_png(room: &Room, total_rooms: usize, cards_dir: &Path) -> Result<PathBuf, String> {
    std::fs::create_dir_all(cards_dir).map_err(|e| format!("create cards dir: {e}"))?;
    let png_path = cards_dir.join(format!("room_{}.png", room.room_index));
    let reward_hint = match room.kind {
        RoomKind::Warmup => "REWARD 40 XP",
        RoomKind::Sprint => "REWARD 60 XP / 2X GOLD",
        RoomKind::Altar => "REWARD +1 HP",
        RoomKind::Mystery => "REWARD 75 XP",
        RoomKind::Nemesis => "REWARD 2X BOUNTY",
        RoomKind::Miniboss => "REWARD 85 XP",
        RoomKind::Boss => "REWARD 160 XP + CHEST",
        RoomKind::Disarm => "UNLOCK CHEST",
        RoomKind::Spark => "60S SPARK // +25 XP",
        RoomKind::Drill => "DRILL // +55 XP",
        RoomKind::Exam => "EXAM // NO HINTS",
        RoomKind::Crossroads => "CHOICE ROOM",
    };
    let latex_lines = if room.latex_display.trim().is_empty() {
        Vec::new()
    } else {
        vec![room.latex_display.clone()]
    };
    let req = CardRenderRequest {
        room_label: format!("ROOM {:02}/{:02}", room.room_index, total_rooms),
        kind: room.kind.label().to_string(),
        title: room.title.clone(),
        limit_str: fmt_limit(room.time_limit_sec),
        reward_str: reward_hint.to_string(),
        prompt_text: room.prompt_markdown.clone(),
        latex_lines,
        output_png: png_path.to_string_lossy().to_string(),
    };
    sympy_bridge::render_quest_card(&req)?;
    Ok(png_path)
}

pub fn rebuild_run_xopp(run: &Run, rooms: &[Room], orientation: &str, runs_dir: &str) -> Result<PathBuf, String> {
    let run_dir = PathBuf::from(runs_dir).join(&run.id);
    let cards_dir = run_dir.join("cards");
    let mut specs = Vec::new();
    for room in rooms {
        let png = if !room.card_png_path.is_empty() && Path::new(&room.card_png_path).exists() {
            PathBuf::from(&room.card_png_path)
        } else {
            render_room_card_png(room, rooms.len(), &cards_dir)?
        };
        specs.push(XoppPageSpec { card_png_path: png });
    }
    let orient = if orientation == "portrait" {
        XoppOrientation::Portrait
    } else {
        XoppOrientation::Landscape
    };
    let xopp_path = run_dir.join(format!(
        "{}_floor{}_{}.xopp",
        run.subject_id,
        run.floor_number,
        run.mode.as_str()
    ));
    builder::write_xopp(&xopp_path, &specs, orient)?;
    Ok(xopp_path)
}

pub(crate) fn task_to_room(run_id: &str, index: i64, kind: RoomKind, task: GeneratedTask) -> Room {
    Room {
        id: uuid::Uuid::new_v4().to_string(),
        run_id: run_id.to_string(),
        room_index: index,
        page_number: index,
        kind,
        title: task.title,
        prompt_markdown: task.prompt_markdown,
        latex_display: task.latex_display,
        sympy_expr: task.sympy_expr,
        expected_units: task.expected_units,
        hints: task.hints,
        solution_steps: task.solution_steps,
        crossroads_options: Vec::new(),
        nemesis_id: None,
        time_limit_sec: task.time_limit_sec.max(120),
        hints_used: 0,
        grade: None,
        status: "pending".to_string(),
        time_spent_sec: 0,
        card_png_path: String::new(),
    }
}

fn nemesis_to_room(run_id: &str, index: i64, enemy: &NemesisEnemy) -> Room {
    Room {
        id: uuid::Uuid::new_v4().to_string(),
        run_id: run_id.to_string(),
        room_index: index,
        page_number: index,
        kind: RoomKind::Nemesis,
        title: enemy.rpg_name.clone(),
        prompt_markdown: enemy.prompt_markdown.clone(),
        latex_display: enemy.latex_display.clone(),
        sympy_expr: enemy.sympy_expr.clone(),
        expected_units: enemy.expected_units.clone(),
        hints: vec!["This problem defeated you previously. Start by listing known values and relations.".into()],
        solution_steps: enemy.solution_steps.clone(),
        crossroads_options: Vec::new(),
        nemesis_id: Some(enemy.id.clone()),
        time_limit_sec: 480,
        hints_used: 0,
        grade: None,
        status: "pending".to_string(),
        time_spent_sec: 0,
        card_png_path: String::new(),
    }
}

pub fn generate_dungeon_run(
    db: &Database,
    subject: &Subject,
    source_ids: &[String],
    mode: RunMode,
    orientation: &str,
    runs_dir: &str,
) -> Result<(Run, Vec<Room>), String> {
    let now = Utc::now();
    let nemesis_list = db.list_nemesis(Some(&subject.id)).map_err(|e| e.to_string())?;
    let due_nemesis = pick_due_nemesis(&nemesis_list, now);

    let adaptive = crate::game::progress_sync::build_adaptive_prompt_note(
        &db.list_mastery(&subject.id).unwrap_or_default(),
        &db.list_recent_telemetry(&subject.id, 15).unwrap_or_default(),
        &nemesis_list,
    );
    let prompt = build_run_prompt(&subject.name, subject.current_floor, due_nemesis.is_some(), &adaptive);
    let raw = nlm_client::query_notebook(&subject.notebook_id, source_ids, &prompt, 180)?;
    let block = extract_json_block(&raw)?;
    let mut payload: GeneratedRunPayload =
        serde_json::from_str(&block).map_err(|e| format!("invalid run JSON: {e}"))?;

    validate_task_expr(&mut payload.warmup);
    for opt in &mut payload.crossroads {
        validate_task_expr(opt);
    }
    validate_task_expr(&mut payload.miniboss);
    validate_task_expr(&mut payload.boss);

    let run_id = uuid::Uuid::new_v4().to_string();
    let r1 = task_to_room(&run_id, 1, RoomKind::Warmup, payload.warmup);

    let options: Vec<CrossroadsOption> = payload
        .crossroads
        .into_iter()
        .take(3)
        .map(|t| CrossroadsOption {
            kind: parse_kind(&t.kind),
            title: t.title,
            prompt_markdown: t.prompt_markdown,
            latex_display: t.latex_display,
            sympy_expr: t.sympy_expr,
            expected_units: t.expected_units,
            hints: t.hints,
            solution_steps: t.solution_steps,
            time_limit_sec: t.time_limit_sec.max(180),
        })
        .collect();
    let r2 = Room {
        id: uuid::Uuid::new_v4().to_string(),
        run_id: run_id.clone(),
        room_index: 2,
        page_number: 2,
        kind: RoomKind::Crossroads,
        title: "Crossroads — select path".to_string(),
        prompt_markdown: "Select 1 of 3 cards in ChronoLoch to unlock Room 02.".to_string(),
        latex_display: String::new(),
        sympy_expr: String::new(),
        expected_units: String::new(),
        hints: Vec::new(),
        solution_steps: Vec::new(),
        crossroads_options: options,
        nemesis_id: None,
        time_limit_sec: 300,
        hints_used: 0,
        grade: None,
        status: "choice_pending".to_string(),
        time_spent_sec: 0,
        card_png_path: String::new(),
    };

    let r3 = match due_nemesis {
        Some(enemy) => nemesis_to_room(&run_id, 3, &enemy),
        None => task_to_room(&run_id, 3, RoomKind::Miniboss, payload.miniboss),
    };
    let r4 = task_to_room(&run_id, 4, RoomKind::Boss, payload.boss);

    let mut rooms = vec![r1, r2, r3, r4];
    let run_dir = PathBuf::from(runs_dir).join(&run_id);
    let cards_dir = run_dir.join("cards");
    for room in &mut rooms {
        let png = render_room_card_png(room, 4, &cards_dir)?;
        room.card_png_path = png.to_string_lossy().to_string();
    }

    let hp = crate::game::relics::starting_hp(&db.list_owned_relics().unwrap_or_default(), 3);
    let mut run = Run {
        id: run_id, subject_id: subject.id.clone(), floor_number: subject.current_floor, mode,
        xopp_path: String::new(), source_ids: source_ids.to_vec(), hp_current: hp, hp_max: hp,
        combo_score: 0, gold_earned: 0, xp_earned: 0, status: "active".to_string(),
        created_at: now.to_rfc3339(), completed_at: None,
    };
    let xopp_path = rebuild_run_xopp(&run, &rooms, orientation, runs_dir)?;
    run.xopp_path = xopp_path.to_string_lossy().to_string();
    db.insert_run(&run, &rooms).map_err(|e| e.to_string())?;
    Ok((run, rooms))
}

pub fn generate_disarm_run(
    db: &Database,
    subject: &Subject,
    source_ids: &[String],
    chest_id: &str,
    orientation: &str,
    runs_dir: &str,
) -> Result<(Run, Vec<Room>), String> {
    let prompt = build_disarm_prompt(&subject.name);
    let raw = nlm_client::query_notebook(&subject.notebook_id, source_ids, &prompt, 120)?;
    let block = extract_json_block(&raw)?;
    let mut task: GeneratedTask =
        serde_json::from_str(&block).map_err(|e| format!("invalid disarm JSON: {e}"))?;
    validate_task_expr(&mut task);

    let run_id = uuid::Uuid::new_v4().to_string();
    let mut room = task_to_room(&run_id, 1, RoomKind::Disarm, task);
    // Reuse nemesis_id field to store chest_id for single-room disarm runs.
    room.nemesis_id = Some(format!("chest:{chest_id}"));
    let cards_dir = PathBuf::from(runs_dir).join(&run_id).join("cards");
    let png = render_room_card_png(&room, 1, &cards_dir)?;
    room.card_png_path = png.to_string_lossy().to_string();

    let mut run = Run {
        id: run_id,
        subject_id: subject.id.clone(),
        floor_number: subject.current_floor,
        mode: RunMode::Disarm,
        xopp_path: String::new(),
        source_ids: source_ids.to_vec(),
        hp_current: 2,
        hp_max: 2,
        combo_score: 0,
        gold_earned: 0,
        xp_earned: 0,
        status: "active".to_string(),
        created_at: Utc::now().to_rfc3339(),
        completed_at: None,
    };
    let rooms = vec![room];
    let xopp_path = rebuild_run_xopp(&run, &rooms, orientation, runs_dir)?;
    run.xopp_path = xopp_path.to_string_lossy().to_string();
    db.insert_run(&run, &rooms).map_err(|e| e.to_string())?;
    Ok((run, rooms))
}
