use std::collections::HashSet;
use std::path::PathBuf;
use std::thread;
use std::time::Instant;

use chrono::Utc;
use eframe::egui;

use crate::ai::step_check;
use crate::audio::{self, SoundCue};
use crate::db::models::{Room, Run};
use crate::db::v2_models::DebriefSummary;
use crate::db::v3_models::PlayerStreak;
use crate::game::consumables::{find_consumable, quantity_of, MAX_STREAK_FREEZES, STEP_CHECK_COST, STREAK_FREEZE_COST};
use crate::game::stats::{compute_subject_stats, SubjectStats};
use crate::game::{dungeon, obsidian_export, pacts, scoring, streak, v3_runs};
use crate::ui::app::ChronoLochApp;
use crate::ui::worker::WorkerResult;
use crate::xopp::launcher;

pub(crate) struct V3State {
    pub consumables: Vec<(String, i64)>,
    pub streak: PlayerStreak,
    pub selected_pacts: HashSet<String>,
    pub active_run_pacts: Vec<String>,
    pub active_pact_mults: (f64, f64),
    pub room_freeze_bonus_sec: i64,
    pub double_down_room_id: Option<String>,
    pub run_started_at: Instant,
    pub subject_stats: SubjectStats,
}

impl Default for V3State {
    fn default() -> Self {
        Self {
            consumables: Vec::new(),
            streak: PlayerStreak::default(),
            selected_pacts: HashSet::new(),
            active_run_pacts: Vec::new(),
            active_pact_mults: (1.0, 1.0),
            room_freeze_bonus_sec: 0,
            double_down_room_id: None,
            run_started_at: Instant::now(),
            subject_stats: SubjectStats::default(),
        }
    }
}

impl ChronoLochApp {
    pub(crate) fn reload_v3_state(&mut self) {
        self.v3.consumables = self.db.list_consumables().unwrap_or_default();
        let mut st = self.db.get_streak().unwrap_or_default();
        if let Some(msg) = streak::refresh_streak(&mut st, Utc::now()) {
            let _ = self.db.save_streak(&st);
            self.status_line = msg;
        }
        self.v3.streak = st;
        if let Some((ref run, _)) = self.active_run {
            if let Ok(Some(ps)) = self.db.get_run_pacts(&run.id) {
                self.v3.active_pact_mults = (ps.xp_mult, ps.gold_mult);
                self.v3.active_run_pacts = ps.pacts;
            } else {
                self.v3.active_run_pacts.clear();
                self.v3.active_pact_mults = (1.0, 1.0);
            }
        } else {
            self.v3.active_run_pacts.clear();
            self.v3.active_pact_mults = (1.0, 1.0);
        }
        if let Some(subj) = self.subjects.get(self.selected_subject_idx) {
            let tel = self.db.list_recent_telemetry(&subj.id, 100).unwrap_or_default();
            self.v3.subject_stats = compute_subject_stats(&tel, &self.mastery_list, Utc::now());
        }
    }

    pub(crate) fn selected_pacts_vec(&self) -> Vec<String> {
        let mut v: Vec<String> = self.v3.selected_pacts.iter().cloned().collect();
        v.sort();
        v
    }

    pub(crate) fn handle_buy_consumable(&mut self, item_id: &str) {
        let Some(def) = find_consumable(item_id) else { return };
        if self.profile.gold < def.cost_gold {
            self.status_line = "ERR // NOT ENOUGH GOLD".into();
            return;
        }
        self.profile.gold -= def.cost_gold;
        let _ = self.db.save_profile(&self.profile);
        let qty = self.db.adjust_consumable(item_id, 1).unwrap_or(0);
        self.v3.consumables = self.db.list_consumables().unwrap_or_default();
        audio::play_cue(SoundCue::Clear, self.profile.settings.muted);
        self.status_line = format!("OK // BOUGHT {} (OWNED: {qty})", def.name);
    }

    pub(crate) fn handle_buy_streak_freeze(&mut self) {
        if self.v3.streak.freezes_owned >= MAX_STREAK_FREEZES {
            self.status_line = "ERR // MAX STREAK FREEZES OWNED".into();
            return;
        }
        if self.profile.gold < STREAK_FREEZE_COST {
            self.status_line = "ERR // NOT ENOUGH GOLD".into();
            return;
        }
        self.profile.gold -= STREAK_FREEZE_COST;
        self.v3.streak.freezes_owned += 1;
        let _ = self.db.save_profile(&self.profile);
        let _ = self.db.save_streak(&self.v3.streak);
        audio::play_cue(SoundCue::Clear, self.profile.settings.muted);
        self.status_line = format!("OK // STREAK FREEZE BOUGHT ({}/{MAX_STREAK_FREEZES})", self.v3.streak.freezes_owned);
    }

    pub(crate) fn handle_use_consumable(&mut self, item_id: &str, ctx: &egui::Context) {
        if quantity_of(&self.v3.consumables, item_id) <= 0 { return; }
        let Some((ref mut run, ref mut rooms)) = self.active_run else { return };
        let Some(room) = rooms.get(self.current_room_idx).cloned() else { return };
        if scoring::is_room_finalized(&room.status) { return; }
        match item_id {
            "time_freeze" => {
                self.v3.room_freeze_bonus_sec += 60;
                self.feedback = "CONSUMED TIME FREEZE (+60s).".into();
                self.feedback_ok = Some(true);
            }
            "shield_patch" => {
                if run.hp_current >= run.hp_max {
                    self.feedback = "HP already full.".into();
                    return;
                }
                run.hp_current += 1;
                let _ = self.db.update_run(run);
                self.feedback = "CONSUMED SHIELD PATCH (+1 HP).".into();
                self.feedback_ok = Some(true);
            }
            "double_down" => {
                if self.v3.double_down_room_id.as_deref() == Some(room.id.as_str()) {
                    self.feedback = "DOUBLE DOWN already active on this room.".into();
                    return;
                }
                self.v3.double_down_room_id = Some(room.id.clone());
                self.feedback = "DOUBLE DOWN ARMED: 2X XP & GOLD ON THIS ROOM.".into();
                self.feedback_ok = Some(true);
            }
            "reroll" => {
                let Some(subj) = self.subjects.get(self.selected_subject_idx).cloned() else { return };
                let (sids, pacts, run_clone, mut rooms_clone) = (run.source_ids.clone(), self.v3.active_run_pacts.clone(), run.clone(), rooms.clone());
                let (orient, runs_dir, tx, ctx_c) = (self.profile.settings.page_orientation.clone(), self.profile.settings.runs_dir.clone(), self.worker_tx.clone(), ctx.clone());
                self.busy = true;
                self.status_line = "WORKING // REROLLING ROOM TASK...".into();
                let _ = self.db.adjust_consumable("reroll", -1);
                self.v3.consumables = self.db.list_consumables().unwrap_or_default();
                thread::spawn(move || {
                    let res = v3_runs::reroll_room_task(&subj, &sids, &room, &pacts).and_then(|task| {
                        let mut next = room.clone();
                        next.title = task.title; next.prompt_markdown = task.prompt_markdown; next.latex_display = task.latex_display;
                        next.sympy_expr = task.sympy_expr; next.expected_units = task.expected_units; next.hints = task.hints;
                        next.solution_steps = task.solution_steps; next.time_limit_sec = task.time_limit_sec; next.hints_used = 0;
                        let cards_dir = PathBuf::from(&runs_dir).join(&run_clone.id).join("cards");
                        next.card_png_path = dungeon::render_room_card_png(&next, rooms_clone.len(), &cards_dir)?.to_string_lossy().into();
                        if let Some(slot) = rooms_clone.iter_mut().find(|r| r.id == next.id) { *slot = next.clone(); }
                        let _ = dungeon::rebuild_run_xopp(&run_clone, &rooms_clone, &orient, &runs_dir)?;
                        Ok(next)
                    });
                    let _ = tx.send(WorkerResult::RoomRerolled { room_id: room.id, room: res });
                    ctx_c.request_repaint();
                });
                return;
            }
            _ => return,
        }
        let _ = self.db.adjust_consumable(item_id, -1);
        self.v3.consumables = self.db.list_consumables().unwrap_or_default();
        audio::play_cue(SoundCue::Hint, self.profile.settings.muted);
    }

    pub(crate) fn trigger_step_check(&mut self, ctx: &egui::Context) {
        let Some((ref run, ref rooms)) = self.active_run else { return };
        let Some(room) = rooms.get(self.current_room_idx).cloned() else { return };
        if scoring::is_room_finalized(&room.status) || pacts::has_pact(&self.v3.active_run_pacts, "no_hints") { return; }
        if self.profile.gold < STEP_CHECK_COST {
            self.feedback = format!("Need {STEP_CHECK_COST}G for STEP CHECK.");
            self.feedback_ok = Some(false);
            return;
        }
        let xopp = PathBuf::from(&run.xopp_path);
        let tmp_dir = PathBuf::from(&self.profile.settings.runs_dir).join(&run.id).join("exports");
        let (url, model, tx, ctx_c) = (self.profile.settings.ollama_url.clone(), self.profile.settings.ollama_model.clone(), self.worker_tx.clone(), ctx.clone());
        self.busy = true;
        self.status_line = format!("WORKING // LIVE STEP CHECK ({model})...");
        thread::spawn(move || {
            let res = launcher::export_handwriting_png(&xopp, room.page_number, &tmp_dir)
                .and_then(|png| step_check::check_steps_ollama(&url, &model, &png, &room.prompt_markdown, &room.latex_display));
            let _ = tx.send(WorkerResult::StepChecked { room_id: room.id, result: res });
            ctx_c.request_repaint();
        });
    }

    pub(crate) fn trigger_start_drill(&mut self, ctx: &egui::Context) {
        let Some(subj) = self.subjects.get(self.selected_subject_idx).cloned() else { return };
        let sids: Vec<String> = self.selected_source_ids.iter().cloned().collect();
        let focus = self.v3.subject_stats.weakest_focus.clone().unwrap_or_else(|| "general weaknesses".into());
        let (pacts, orient, runs_dir, db, tx, ctx_c) = (self.selected_pacts_vec(), self.profile.settings.page_orientation.clone(), self.profile.settings.runs_dir.clone(), self.db.clone(), self.worker_tx.clone(), ctx.clone());
        self.busy = true;
        self.status_line = format!("WORKING // GENERATING 3-ROOM DRILL ({focus})...");
        thread::spawn(move || {
            let _ = tx.send(WorkerResult::RunGenerated(v3_runs::generate_drill_run(&db, &subj, &sids, &focus, &pacts, &orient, &runs_dir)));
            ctx_c.request_repaint();
        });
    }

    pub(crate) fn trigger_start_exam(&mut self, ctx: &egui::Context) {
        let Some(subj) = self.subjects.get(self.selected_subject_idx).cloned() else { return };
        let sids: Vec<String> = self.selected_source_ids.iter().cloned().collect();
        let (pacts, orient, runs_dir, db, tx, ctx_c) = (self.selected_pacts_vec(), self.profile.settings.page_orientation.clone(), self.profile.settings.runs_dir.clone(), self.db.clone(), self.worker_tx.clone(), ctx.clone());
        self.busy = true;
        self.status_line = "WORKING // GENERATING 6-ROOM EXAM BOSS...".into();
        thread::spawn(move || {
            let _ = tx.send(WorkerResult::RunGenerated(v3_runs::generate_exam_run(&db, &subj, &sids, &pacts, &orient, &runs_dir)));
            ctx_c.request_repaint();
        });
    }

    pub(crate) fn handle_install_desktop(&mut self, ctx: &egui::Context) {
        let script = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("scripts/install_desktop.sh");
        let (tx, ctx_c) = (self.worker_tx.clone(), ctx.clone());
        self.busy = true;
        self.status_line = "WORKING // BUILDING RELEASE & INSTALLING DESKTOP ENTRY...".into();
        thread::spawn(move || {
            let res = std::process::Command::new("bash").arg(script).output().map_err(|e| e.to_string()).and_then(|o| {
                if o.status.success() { Ok(String::from_utf8_lossy(&o.stdout).trim().to_string()) } else { Err(String::from_utf8_lossy(&o.stderr).trim().to_string()) }
            });
            let _ = tx.send(WorkerResult::DesktopInstalled(res));
            ctx_c.request_repaint();
        });
    }

    pub(crate) fn on_v3_room_cleared(&mut self, room_id: &str, xp: i64, gold: i64) -> (i64, i64) {
        let (px, pg) = self.v3.active_pact_mults;
        let dd = if self.v3.double_down_room_id.as_deref() == Some(room_id) {
            self.v3.double_down_room_id = None; 2.0
        } else { 1.0 };
        if streak::record_daily_activity(&mut self.v3.streak, Utc::now()) {
            let _ = self.db.save_streak(&self.v3.streak);
        }
        (((xp as f64) * px * dd).round() as i64, ((gold as f64) * pg * dd).round() as i64)
    }

    pub(crate) fn export_v3_obsidian(&self, run: &Run, rooms: &[Room], debrief: &DebriefSummary) -> String {
        obsidian_export::export_run_to_obsidian(&self.profile.settings.obsidian_vault_dir, &debrief.subject_name, run, rooms, debrief)
            .unwrap_or_else(|e| format!("ERR: {e}"))
    }

    pub(crate) fn handle_v3_worker(&mut self, msg: WorkerResult, ctx: &egui::Context) {
        match msg {
            WorkerResult::StepChecked { result: Ok(sc), .. } => {
                self.profile.gold = (self.profile.gold - STEP_CHECK_COST).max(0);
                let _ = self.db.save_profile(&self.profile);
                self.feedback = format!("STEP CHECK [{}] {}: {} (-{STEP_CHECK_COST}G)", if sc.ok_so_far { "OK" } else { "WARN" }, sc.line_ref, sc.diagnosis);
                self.feedback_ok = Some(sc.ok_so_far);
                self.status_line = "OK // STEP CHECK COMPLETE".into();
            }
            WorkerResult::StepChecked { result: Err(e), .. } => {
                self.feedback = format!("ERR // {e}"); self.feedback_ok = Some(false); self.status_line = format!("ERR // {e}");
            }
            WorkerResult::RoomRerolled { room_id, room: Ok(new_room) } => {
                ctx.forget_image(&format!("file://{}", new_room.card_png_path));
                if let Some((_, ref mut rooms)) = self.active_run {
                    if let Some(slot) = rooms.iter_mut().find(|r| r.id == room_id) { *slot = new_room; let _ = self.db.update_room(slot); }
                }
                self.room_started_at = Instant::now(); self.v3.room_freeze_bonus_sec = 0; self.v3.double_down_room_id = None;
                self.feedback = "ROOM REROLLED // NEW TASK LOADED.".into(); self.feedback_ok = Some(true); self.status_line = "OK // ROOM REROLLED".into();
            }
            WorkerResult::RoomRerolled { room: Err(e), .. } => { self.feedback = format!("ERR // {e}"); self.feedback_ok = Some(false); }
            WorkerResult::DesktopInstalled(Ok(msg)) => self.status_line = format!("OK // {msg}"),
            WorkerResult::DesktopInstalled(Err(e)) => self.status_line = format!("ERR // {e}"),
            _ => {}
        }
    }
}
