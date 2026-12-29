use std::path::PathBuf;
use std::thread;
use std::time::Instant;

use chrono::Utc;
use eframe::egui;

use crate::ai::vision_judge;
use crate::audio::{self, SoundCue};
use crate::db::models::RunMode;
use crate::game::{cooldowns, dungeon, nemesis, scoring};
use crate::sources::{lecture_ranker, nlm_client};
use crate::ui::app::{ChronoLochApp, Tab};
use crate::ui::worker::WorkerResult;
use crate::xopp::launcher;

impl ChronoLochApp {
    pub(crate) fn trigger_refresh_sources(&mut self, ctx: &egui::Context) {
        let Some(subj) = self.subjects.get(self.selected_subject_idx).cloned() else {
            return;
        };
        let limit = self.profile.settings.default_lecture_count;
        self.busy = true;
        self.status_line = format!("WORKING // NLM SOURCE LIST ({})", subj.name);
        let tx = self.worker_tx.clone();
        let ctx = ctx.clone();
        thread::spawn(move || {
            let res = nlm_client::list_sources(&subj.notebook_id)
                .map(|raw| lecture_ranker::rank_latest_sources(&raw, 30.max(limit)));
            let _ = tx.send(WorkerResult::SourcesLoaded(res));
            ctx.request_repaint();
        });
    }

    pub(crate) fn trigger_start_run(
        &mut self,
        mode: RunMode,
        disarm_chest_id: Option<String>,
        ctx: &egui::Context,
    ) {
        let Some(subj) = self.subjects.get(self.selected_subject_idx).cloned() else {
            return;
        };
        let src_ids: Vec<String> = self.selected_source_ids.iter().cloned().collect();
        let orientation = self.profile.settings.page_orientation.clone();
        let runs_dir = self.profile.settings.runs_dir.clone();
        let db = self.db.clone();
        let tx = self.worker_tx.clone();
        let ctx = ctx.clone();
        self.busy = true;
        self.status_line = "WORKING // GENERATING DUNGEON VIA NLM + SYMPY...".to_string();
        thread::spawn(move || {
            let res = match disarm_chest_id {
                Some(cid) => {
                    dungeon::generate_disarm_run(&db, &subj, &src_ids, &cid, &orientation, &runs_dir)
                }
                None => {
                    dungeon::generate_dungeon_run(&db, &subj, &src_ids, mode, &orientation, &runs_dir)
                }
            };
            let _ = tx.send(WorkerResult::RunGenerated(res));
            ctx.request_repaint();
        });
    }

    pub(crate) fn trigger_check_sympy(&mut self, ctx: &egui::Context) {
        let Some((_, ref rooms)) = self.active_run else { return };
        let Some(room) = rooms.get(self.current_room_idx).cloned() else { return };
        let ans = self.answer_input.clone();
        if ans.trim().is_empty() {
            self.feedback = "Enter an answer first (or use VISION).".to_string();
            self.feedback_ok = Some(false);
            return;
        }
        let elapsed = self.room_started_at.elapsed().as_secs() as i64;
        self.busy = true;
        self.status_line = "WORKING // SYMPY CHECK...".to_string();
        let tx = self.worker_tx.clone();
        let ctx = ctx.clone();
        thread::spawn(move || {
            let res = vision_judge::judge_tier1_sympy(
                &ans,
                &room.sympy_expr,
                &room.expected_units,
                room.hints_used,
                elapsed,
                room.time_limit_sec,
            );
            let _ = tx.send(WorkerResult::Judged { room_id: room.id, result: res });
            ctx.request_repaint();
        });
    }

    pub(crate) fn trigger_check_vision(&mut self, ctx: &egui::Context) {
        let Some((ref run, ref rooms)) = self.active_run else { return };
        let Some(room) = rooms.get(self.current_room_idx).cloned() else { return };
        let xopp = PathBuf::from(&run.xopp_path);
        let key = self.profile.settings.gemini_api_key.clone();
        let tmp_dir = PathBuf::from(&self.profile.settings.runs_dir).join(&run.id).join("exports");
        self.busy = true;
        self.status_line = "WORKING // EXPORTING XOPP & GEMINI VISION...".to_string();
        let tx = self.worker_tx.clone();
        let ctx = ctx.clone();
        thread::spawn(move || {
            let res = launcher::export_page_png(&xopp, room.page_number, &tmp_dir).and_then(|png| {
                vision_judge::judge_tier2_gemini(
                    &key,
                    &png,
                    &room.prompt_markdown,
                    &room.sympy_expr,
                    &room.solution_steps,
                )
            });
            let _ = tx.send(WorkerResult::Judged { room_id: room.id, result: res });
            ctx.request_repaint();
        });
    }

    pub(crate) fn handle_hint(&mut self) {
        let Some((ref mut run, ref mut rooms)) = self.active_run else { return };
        let Some(room) = rooms.get_mut(self.current_room_idx) else { return };
        if (room.hints_used as usize) >= room.hints.len() {
            self.feedback = "All hint scrolls already revealed.".to_string();
            self.feedback_ok = None;
            return;
        }
        let cost = scoring::charge_hint(&mut self.profile, &mut run.hp_current);
        room.hints_used += 1;
        let _ = self.db.save_profile(&self.profile);
        let _ = self.db.update_run(run);
        let _ = self.db.update_room(room);
        audio::play_cue(SoundCue::Hint, self.profile.settings.muted);
        self.feedback = format!("HINT #{} UNLOCKED ({cost})", room.hints_used);
        self.feedback_ok = None;
    }

    pub(crate) fn handle_retreat(&mut self) {
        let Some((ref mut run, ref mut rooms)) = self.active_run else { return };
        let Some(room) = rooms.get_mut(self.current_room_idx) else { return };
        let existing = self.enemies.iter().find(|n| Some(&n.id) == room.nemesis_id.as_ref());
        let promoted = nemesis::promote_room_to_nemesis(&run.subject_id, room, existing, Utc::now());
        let _ = self.db.upsert_nemesis(&promoted);
        room.status = "retreated".to_string();
        run.combo_score = 0;
        let _ = self.db.update_room(room);
        let _ = self.db.update_run(run);
        self.enemies = self.db.list_nemesis(None).unwrap_or_default();
        audio::play_cue(SoundCue::Fail, self.profile.settings.muted);
        self.feedback = format!("RETREATED -> {}", promoted.rpg_name);
        self.feedback_ok = Some(false);
    }

    pub(crate) fn handle_pick_crossroads(&mut self, opt_idx: usize, ctx: &egui::Context) {
        let Some((ref run, ref mut rooms)) = self.active_run else { return };
        let Some(room) = rooms.get_mut(self.current_room_idx) else { return };
        let Some(opt) = room.crossroads_options.get(opt_idx).cloned() else { return };
        room.kind = opt.kind;
        room.title = opt.title;
        room.prompt_markdown = opt.prompt_markdown;
        room.latex_display = opt.latex_display;
        room.sympy_expr = opt.sympy_expr;
        room.expected_units = opt.expected_units;
        room.hints = opt.hints;
        room.solution_steps = opt.solution_steps;
        room.time_limit_sec = opt.time_limit_sec;
        room.status = "pending".to_string();
        room.card_png_path.clear();
        let _ = self.db.update_room(room);
        self.room_started_at = Instant::now();

        let room_clone = room.clone();
        let run_clone = run.clone();
        let rooms_clone = rooms.clone();
        let orientation = self.profile.settings.page_orientation.clone();
        let runs_dir = self.profile.settings.runs_dir.clone();
        let tx = self.worker_tx.clone();
        let ctx = ctx.clone();
        self.busy = true;
        self.status_line = "WORKING // REBUILDING XOPP FOR CHOSEN ROOM...".to_string();
        thread::spawn(move || {
            let res = dungeon::rebuild_run_xopp(&run_clone, &rooms_clone, &orientation, &runs_dir);
            let card_path = PathBuf::from(&runs_dir)
                .join(&run_clone.id)
                .join("cards")
                .join(format!("room_{}.png", room_clone.room_index))
                .to_string_lossy()
                .to_string();
            let _ = tx.send(WorkerResult::CardRebuilt {
                room_id: room_clone.id,
                card_png_path: card_path,
                xopp_path: res.as_ref().map(|p| p.to_string_lossy().to_string()).unwrap_or_default(),
                error: res.err(),
            });
            ctx.request_repaint();
        });
    }

    pub(crate) fn handle_redraw_card(&mut self, ctx: &egui::Context) {
        let Some((ref run, ref rooms)) = self.active_run else { return };
        let Some(room) = rooms.get(self.current_room_idx).cloned() else { return };
        let run_clone = run.clone();
        let mut rooms_clone = rooms.clone();
        let total = rooms_clone.len();
        let orientation = self.profile.settings.page_orientation.clone();
        let runs_dir = self.profile.settings.runs_dir.clone();
        let tx = self.worker_tx.clone();
        let ctx = ctx.clone();
        self.busy = true;
        self.status_line = "WORKING // REDRAWING QUEST CARD + XOPP...".to_string();
        thread::spawn(move || {
            let cards_dir = PathBuf::from(&runs_dir).join(&run_clone.id).join("cards");
            let png_res = dungeon::render_room_card_png(&room, total, &cards_dir);
            let (card_path, xopp_path, error) = match png_res {
                Ok(png) => {
                    let path_str = png.to_string_lossy().to_string();
                    if let Some(r) = rooms_clone.iter_mut().find(|x| x.id == room.id) {
                        r.card_png_path = path_str.clone();
                    }
                    match dungeon::rebuild_run_xopp(&run_clone, &rooms_clone, &orientation, &runs_dir) {
                        Ok(xp) => (path_str, xp.to_string_lossy().to_string(), None),
                        Err(e) => (path_str, String::new(), Some(e)),
                    }
                }
                Err(e) => (String::new(), String::new(), Some(e)),
            };
            let _ = tx.send(WorkerResult::CardRebuilt {
                room_id: room.id,
                card_png_path: card_path,
                xopp_path,
                error,
            });
            ctx.request_repaint();
        });
    }

    pub(crate) fn complete_active_run(&mut self) {
        let Some((mut run, rooms)) = self.active_run.take() else { return };
        let now = Utc::now();
        run.status = "completed".to_string();
        run.completed_at = Some(now.to_rfc3339());
        let _ = self.db.update_run(&run);

        if run.mode == RunMode::Campaign {
            if let Ok(Some(mut subj)) = self.db.get_subject(&run.subject_id) {
                cooldowns::lock_next_floor(&mut subj, self.profile.settings.cooldown_hours, now);
                let _ = self.db.update_subject_progress(&subj);
            }
            if self.chests.len() < cooldowns::MAX_CHEST_SLOTS {
                let s_count = rooms.iter().filter(|r| r.grade.as_deref() == Some("S")).count();
                let rarity = cooldowns::roll_chest_rarity(s_count, run.floor_number);
                let chest = cooldowns::build_chest(&run.subject_id, rarity, now);
                let _ = self.db.upsert_chest(&chest);
            }
            audio::play_cue(SoundCue::Lock, self.profile.settings.muted);
            self.status_line = format!(
                "RUN COMPLETE // +{} XP +{}G // NEXT FLOOR LOCKED ({}H)",
                run.xp_earned, run.gold_earned, self.profile.settings.cooldown_hours
            );
        } else if run.mode == RunMode::Disarm {
            if let Some(cid) = rooms
                .first()
                .and_then(|r| r.nemesis_id.as_deref())
                .and_then(|tag| tag.strip_prefix("chest:"))
            {
                if let Some(mut chest) = self.chests.iter().find(|c| c.id == cid).cloned() {
                    chest.disarmed = true;
                    let _ = self.db.upsert_chest(&chest);
                }
            }
            self.status_line = "CHEST DISARMED // READY TO OPEN".to_string();
        } else {
            self.status_line = format!("ARENA COMPLETE // +{} XP +{}G", run.xp_earned, run.gold_earned);
        }
        self.reload_meta();
        self.tab = Tab::Portal;
    }

    pub(crate) fn toggle_hud_mode(&mut self, ctx: &egui::Context) {
        self.compact_hud = !self.compact_hud;
        if self.compact_hud {
            self.tab = Tab::Run;
            ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(egui::WindowLevel::AlwaysOnTop));
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(360.0, 290.0)));
        } else {
            ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(egui::WindowLevel::Normal));
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(1080.0, 720.0)));
        }
    }
}
