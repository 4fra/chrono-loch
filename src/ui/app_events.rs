use std::path::PathBuf;
use std::thread;
use std::time::Instant;

use chrono::Utc;
use eframe::egui;

use crate::ai::vision_judge::JudgeResult;
use crate::audio::{self, SoundCue};
use crate::db::models::{RoomKind, RunMode};
use crate::game::{cooldowns, nemesis, scoring};
use crate::ui::app::{ChronoLochApp, Tab};
use crate::ui::chests_view::ChestsAction;
use crate::ui::portal_view::PortalAction;
use crate::ui::run_hud_view::RunHudAction;
use crate::ui::settings_view::SettingsAction;
use crate::ui::worker::WorkerResult;
use crate::xopp::ipc_server::IpcEvent;
use crate::xopp::launcher;

impl ChronoLochApp {
    pub(crate) fn poll_worker(&mut self, ctx: &egui::Context) {
        while let Ok(msg) = self.worker_rx.try_recv() {
            self.busy = false;
            match msg {
                WorkerResult::SourcesLoaded(Ok(list)) => {
                    let n = self.profile.settings.default_lecture_count;
                    self.selected_source_ids = list.iter().take(n).map(|s| s.id.clone()).collect();
                    self.ranked_sources = list;
                    self.status_line = format!("OK // LOADED {} SOURCES", self.ranked_sources.len());
                }
                WorkerResult::SourcesLoaded(Err(e)) => self.status_line = format!("ERR // {e}"),
                WorkerResult::RunGenerated(Ok((run, rooms))) => {
                    let path = PathBuf::from(&run.xopp_path);
                    let warn = launcher::launch_xournalpp(&path)
                        .err()
                        .map(|e| format!(" (launch warn: {e})"))
                        .unwrap_or_default();
                    self.active_bag = Some(crate::game::bag::new_bag(&run.id));
                    let _ = self.db.upsert_run_bag(self.active_bag.as_ref().unwrap());
                    self.score_tally = None;
                    self.active_run = Some((run, rooms));
                    self.current_room_idx = 0;
                    self.room_started_at = Instant::now();
                    self.v3.run_started_at = Instant::now();
                    self.v3.room_freeze_bonus_sec = 0;
                    self.v3.double_down_room_id = None;
                    self.reload_v3_state();
                    self.answer_input.clear();
                    self.feedback.clear();
                    self.tab = Tab::Run;
                    audio::play_cue(SoundCue::Portal, self.profile.settings.muted);
                    self.status_line = format!("RUN ACTIVE{warn}");
                }
                WorkerResult::RunGenerated(Err(e)) => self.status_line = format!("ERR // {e}"),
                WorkerResult::Judged { room_id, result } => self.apply_judge_result(&room_id, result),
                WorkerResult::CardRebuilt { room_id, card_png_path, xopp_path, error } => {
                    if !card_png_path.is_empty() {
                        ctx.forget_image(&format!("file://{card_png_path}"));
                    }
                    if let Some((ref mut run, ref mut rooms)) = self.active_run {
                        if let Some(r) = rooms.iter_mut().find(|x| x.id == room_id) {
                            if !card_png_path.is_empty() {
                                r.card_png_path = card_png_path;
                                let _ = self.db.update_room(r);
                            }
                        }
                        if !xopp_path.is_empty() {
                            run.xopp_path = xopp_path;
                            let _ = self.db.update_run(run);
                        }
                    }
                    self.status_line = error
                        .map(|e| format!("WARN // {e}"))
                        .unwrap_or_else(|| "OK // CARD & XOPP UPDATED".into());
                }
                WorkerResult::PluginInstalled(Ok(msg)) => self.status_line = format!("OK // {msg}"),
                WorkerResult::PluginInstalled(Err(e)) => self.status_line = format!("ERR // {e}"),
                WorkerResult::NlmSynced(Ok(msg)) => {
                    if let Some(ref mut d) = self.debrief { d.nlm_sync_note = msg.clone(); }
                    self.status_line = format!("OK // {msg}");
                }
                WorkerResult::NlmSynced(Err(e)) => {
                    if let Some(ref mut d) = self.debrief { d.nlm_sync_note = format!("WARN: {e}"); }
                    self.status_line = format!("WARN // NLM SYNC: {e}");
                }
                other => self.handle_v3_worker(other, ctx),
            }
        }
    }

    pub(crate) fn apply_judge_result(&mut self, room_id: &str, result: Result<JudgeResult, String>) {
        let Ok(res) = result else {
            self.feedback = format!("ERR // {}", result.unwrap_err());
            self.feedback_ok = Some(false);
            return;
        };
        let Some((ref mut run, ref mut rooms)) = self.active_run else { return };
        let Some(room) = rooms.iter_mut().find(|r| r.id == room_id) else { return };
        if scoring::is_room_finalized(&room.status) {
            self.feedback = "Room already closed — reward already granted. Proceed to NEXT ROOM.".to_string();
            self.feedback_ok = None;
            return;
        }
        room.grade = Some(res.grade.clone());
        room.time_spent_sec = self.room_started_at.elapsed().as_secs() as i64;
        if res.is_correct {
            room.status = "cleared".to_string();
            let (cb, nh, el, lm, kind) = (run.combo_score, room.hints_used == 0, room.time_spent_sec, room.time_limit_sec, room.kind);
            let (topic, rid, sid, sids) = (room.title.clone(), run.id.clone(), run.subject_id.clone(), run.source_ids.clone());
            let (bxp, bg) = scoring::room_reward(kind, &res.grade, cb, self.profile.active_curses.len());
            run.combo_score += 1;
            let vendetta = kind == RoomKind::Nemesis && crate::game::relics::has_equipped(&self.owned_relics, "vendetta_sigil");
            if (kind == RoomKind::Altar || vendetta) && run.hp_current < run.hp_max { run.hp_current += 1; }
            if let Some(ref nid) = room.nemesis_id {
                if let Some(enemy) = self.enemies.iter().find(|e| &e.id == nid).cloned() {
                    let _ = self.db.upsert_nemesis(&nemesis::mark_defeated(enemy, Utc::now()));
                }
            }
            let _ = self.db.update_room(room);
            let _ = self.db.update_run(run);
            let cleared_cnt = rooms.iter().filter(|r| r.status == "cleared").count();
            let dispelled = scoring::advance_clean_curses(&mut self.profile);
            let (xp, gold) = self.record_v2_clear(crate::ui::app_v2::ClearEvent {
                run_id: rid, subject_id: sid, source_ids: sids, kind, topic,
                grade: res.grade.clone(), no_hints: nh, elapsed_sec: el, limit_sec: lm,
                combo_before: cb, base_xp: bxp, base_gold: bg, cleared_count: cleared_cnt, dispelled,
            });
            if let Some((ref mut r2, _)) = self.active_run {
                r2.xp_earned += xp; r2.gold_earned += gold; let _ = self.db.update_run(r2);
            }
            audio::play_cue(if res.grade == "S" { SoundCue::Crit } else { SoundCue::Clear }, self.profile.settings.muted);
            self.feedback = format!("[{}] {} // +{} XP +{}G (BAG){}", res.grade, res.feedback, xp, gold, if dispelled > 0 { " // CURSE DISPELLED!" } else { "" });
            self.feedback_ok = Some(true);
        } else {
            run.combo_score = 0;
            run.hp_current = (run.hp_current - 1).max(0);
            scoring::apply_mistake_curse(&mut self.profile, res.mistake_tag.as_deref());
            audio::play_cue(SoundCue::Fail, self.profile.settings.muted);
            let _ = self.db.update_room(room);
            let _ = self.db.update_run(run);
            let _ = self.db.insert_telemetry(&crate::db::v2_models::TelemetryEntry {
                id: uuid::Uuid::new_v4().to_string(), subject_id: run.subject_id.clone(), topic: room.title.clone(),
                grade: "FAIL".into(), mistake_tag: res.mistake_tag.clone(), source_ids: run.source_ids.clone(), recorded_at: Utc::now().to_rfc3339(),
            });
            self.feedback = format!("[FAIL] {}", res.feedback);
            self.feedback_ok = Some(false);
        }
        let _ = self.db.save_profile(&self.profile);
        self.enemies = self.db.list_nemesis(None).unwrap_or_default();
        self.status_line = format!("JUDGED ({})", res.source);
    }

    pub(crate) fn poll_ipc(&mut self, ctx: &egui::Context) {
        while let Ok(ev) = self.ipc_rx.try_recv() {
            match ev {
                IpcEvent::Submit(p) => {
                    if let Some((_, ref rooms)) = self.active_run {
                        if let Some(idx) = rooms.iter().position(|r| r.page_number == p.page) {
                            self.current_room_idx = idx;
                        }
                    }
                    self.tab = Tab::Run;
                    if self.vision_enabled() {
                        self.trigger_check_vision(ctx);
                    } else {
                        self.status_line = "IPC SUBMIT // ENTER ANS OR ENABLE VISION IN CFG".into();
                    }
                }
                IpcEvent::Hint(_) => self.handle_hint(),
                IpcEvent::Retreat(_) => self.handle_retreat(),
            }
        }
    }

    pub(crate) fn handle_portal_action(&mut self, act: PortalAction, ctx: &egui::Context) {
        match act {
            PortalAction::SubjectChanged => { self.reload_local_notes(); self.reload_v2_state(); self.reload_v3_state(); }
            PortalAction::RefreshSources => self.trigger_refresh_sources(ctx),
            PortalAction::SyncNlm => self.trigger_sync_nlm(ctx),
            PortalAction::StartCampaign => self.trigger_start_run(RunMode::Campaign, None, ctx),
            PortalAction::StartArena => self.trigger_start_run(RunMode::Arena, None, ctx),
            PortalAction::StartSpark => self.trigger_start_spark(ctx),
            PortalAction::StartExam => self.trigger_start_exam(ctx),
            PortalAction::ResumeRun => self.tab = Tab::Run,
            PortalAction::ClaimBounty(id) => self.handle_claim_bounty(&id),
        }
    }

    pub(crate) fn handle_run_action(&mut self, act: RunHudAction, ctx: &egui::Context) {
        match act {
            RunHudAction::PickCrossroads(i) => self.handle_pick_crossroads(i, ctx),
            RunHudAction::CheckSympy => self.trigger_check_sympy(ctx),
            RunHudAction::CheckVision => self.trigger_check_vision(ctx),
            RunHudAction::StepCheck => self.trigger_step_check(ctx),
            RunHudAction::UseConsumable(id) => self.handle_use_consumable(&id, ctx),
            RunHudAction::RequestHint => self.handle_hint(),
            RunHudAction::Retreat => self.handle_retreat(),
            RunHudAction::OpenXopp => {
                if let Some((ref run, _)) = self.active_run {
                    if let Err(e) = launcher::launch_xournalpp(&PathBuf::from(&run.xopp_path)) {
                        self.status_line = format!("ERR // {e}");
                    }
                }
            }
            RunHudAction::RedrawCard => self.handle_redraw_card(ctx),
            RunHudAction::NextRoom => {
                if let Some((_, ref rooms)) = self.active_run {
                    if self.current_room_idx + 1 < rooms.len() {
                        self.current_room_idx += 1;
                        self.answer_input.clear(); self.feedback.clear();
                        self.show_steps = false; self.score_tally = None;
                        self.v3.room_freeze_bonus_sec = 0; self.v3.double_down_room_id = None;
                        self.room_started_at = Instant::now();
                    }
                }
            }
            RunHudAction::CashOut => self.finalize_run_with_debrief(true, ctx),
            RunHudAction::CompleteRun => self.complete_active_run(ctx),
            RunHudAction::ToggleHud => self.toggle_hud_mode(ctx),
        }
    }

    pub(crate) fn handle_chest_action(&mut self, act: ChestsAction, ctx: &egui::Context) {
        match act {
            ChestsAction::OpenChest(id) => {
                if let Some(mut c) = self.chests.iter().find(|x| x.id == id).cloned() {
                    if c.opened_at.is_some() {
                        return;
                    }
                    let (xp, gold, summary) = cooldowns::chest_reward(c.rarity);
                    c.opened_at = Some(Utc::now().to_rfc3339());
                    c.reward_summary = Some(summary.clone());
                    scoring::apply_xp_gold(&mut self.profile, xp, gold);
                    let _ = self.db.upsert_chest(&c);
                    let _ = self.db.save_profile(&self.profile);
                    audio::play_cue(SoundCue::Crit, self.profile.settings.muted);
                    self.chests = self.db.list_chests(false).unwrap_or_default();
                    self.status_line = format!("OPENED // {summary}");
                }
            }
            ChestsAction::DisarmChest(id) => {
                self.trigger_start_run(RunMode::Disarm, Some(id), ctx);
            }
        }
    }

    pub(crate) fn handle_settings_action(&mut self, act: SettingsAction, ctx: &egui::Context) {
        match act {
            SettingsAction::SaveSettings => {
                let _ = self.db.save_profile(&self.profile);
                self.status_line = "OK // CONFIG SAVED".into();
            }
            SettingsAction::SaveSubject { id, notebook_id, local_dir } => {
                let _ = self.db.update_subject_notebook(&id, &notebook_id, &local_dir);
                self.reload_local_notes();
                self.status_line = format!("OK // UPDATED {id}");
            }
            SettingsAction::InstallPlugin => {
                let script = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .join("xournalpp-plugin/ChronoLoch/install.sh");
                let tx = self.worker_tx.clone();
                let ctx = ctx.clone();
                thread::spawn(move || {
                    let res = std::process::Command::new("bash")
                        .arg(script)
                        .output()
                        .map_err(|e| e.to_string())
                        .and_then(|o| {
                            if o.status.success() {
                                Ok(String::from_utf8_lossy(&o.stdout).trim().to_string())
                            } else {
                                Err(String::from_utf8_lossy(&o.stderr).trim().to_string())
                            }
                        });
                    let _ = tx.send(WorkerResult::PluginInstalled(res));
                    ctx.request_repaint();
                });
            }
            SettingsAction::InstallDesktop => self.handle_install_desktop(ctx),
        }
    }
}
