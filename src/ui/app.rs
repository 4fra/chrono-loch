use std::collections::HashSet;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::Utc;
use eframe::egui;

use crate::db::models::{Chest, NemesisEnemy, PlayerProfile, Room, Run, Subject};
use crate::db::v2_models::{DailyBounty, DebriefSummary, LectureMastery, RunBag};
use crate::db::Database;
use crate::game::cooldowns;
use crate::sources::{lecture_ranker, local_notes};
use crate::ui::ascii_widgets::{format_xp_bar, ScoreTally};
use crate::ui::chests_view::render_chests;
use crate::ui::debrief_view::render_debrief;
use crate::ui::nemesis_view::render_nemesis;
use crate::ui::portal_view::{render_portal, PortalInput};
use crate::ui::run_hud_view::{render_run_hud, RunHudInput};
use crate::ui::settings_view::render_settings;
use crate::ui::shop_view::render_shop;
use crate::ui::stats_view::render_stats;
use crate::ui::theme::{apply_utilitarian_theme, flat_frame, AMBER, BG_BASE, BORDER, GREEN, RED, TEXT_MUTED};
use crate::ui::worker::WorkerResult;
use crate::xopp::ipc_server::{self, IpcEvent};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab { Portal, Run, Chests, Nemesis, Relics, Stats, Debrief, Cfg }

pub struct ChronoLochApp {
    pub(crate) db: Arc<Database>,
    pub(crate) subjects: Vec<Subject>,
    pub(crate) selected_subject_idx: usize,
    pub(crate) ranked_sources: Vec<lecture_ranker::RankedSource>,
    pub(crate) selected_source_ids: HashSet<String>,
    pub(crate) local_notes: Vec<local_notes::LocalNote>,
    pub(crate) mastery_list: Vec<LectureMastery>,
    pub(crate) daily_bounties: Vec<DailyBounty>,
    pub(crate) owned_relics: Vec<(String, bool)>,
    pub(crate) active_bag: Option<RunBag>,
    pub(crate) score_tally: Option<ScoreTally>,
    pub(crate) debrief: Option<DebriefSummary>,
    pub(crate) profile: PlayerProfile,
    pub(crate) chests: Vec<Chest>,
    pub(crate) enemies: Vec<NemesisEnemy>,
    pub(crate) active_run: Option<(Run, Vec<Room>)>,
    pub(crate) current_room_idx: usize,
    pub(crate) answer_input: String,
    pub(crate) room_started_at: Instant,
    pub(crate) show_steps: bool,
    pub(crate) feedback: String,
    pub(crate) feedback_ok: Option<bool>,
    pub(crate) status_line: String,
    pub(crate) busy: bool,
    pub(crate) compact_hud: bool,
    pub(crate) tab: Tab,
    pub(crate) worker_tx: Sender<WorkerResult>,
    pub(crate) worker_rx: Receiver<WorkerResult>,
    pub(crate) ipc_rx: Receiver<IpcEvent>,
    pub(crate) v3: crate::ui::app_v3::V3State,
}

impl ChronoLochApp {
    pub fn new(cc: &eframe::CreationContext<'_>, db: Database) -> Self {
        apply_utilitarian_theme(&cc.egui_ctx);
        egui_extras::install_image_loaders(&cc.egui_ctx);
        let db = Arc::new(db);
        let mut subjects = db.list_subjects().unwrap_or_default();
        let now = Utc::now();
        for s in &mut subjects {
            cooldowns::refresh_stability_rust(s, now);
            let _ = db.update_subject_progress(s);
        }
        let profile = db.get_profile().unwrap_or(PlayerProfile {
            xp: 0,
            level: 1,
            gold: 60,
            active_curses: Vec::new(),
            settings: Default::default(),
        });
        let chests = db.list_chests(false).unwrap_or_default();
        let enemies = db.list_nemesis(None).unwrap_or_default();
        let active_run = db.get_active_run().ok().flatten();
        let active_bag = active_run.as_ref().and_then(|(r, _)| db.get_run_bag(&r.id).ok().flatten());
        let local_notes = subjects.first().map(|s| local_notes::scan_recent_notes(&s.local_dir, 8)).unwrap_or_default();
        let (worker_tx, worker_rx) = mpsc::channel();
        let (ipc_tx, ipc_rx) = mpsc::channel();
        ipc_server::spawn_ipc_server(ipc_tx, cc.egui_ctx.clone());

        let mut app = Self {
            db, subjects, selected_subject_idx: 0, ranked_sources: Vec::new(),
            selected_source_ids: HashSet::new(), local_notes, mastery_list: Vec::new(),
            daily_bounties: Vec::new(), owned_relics: Vec::new(), active_bag,
            score_tally: None, debrief: None, profile, chests, enemies, active_run,
            current_room_idx: 0, answer_input: String::new(), room_started_at: Instant::now(),
            show_steps: false, feedback: String::new(), feedback_ok: None,
            status_line: "READY // IPC 127.0.0.1:47321".to_string(), busy: false,
            compact_hud: false, tab: Tab::Portal, worker_tx, worker_rx, ipc_rx,
            v3: Default::default(),
        };
        app.reload_v2_state();
        app.reload_v3_state();
        app
    }

    pub(crate) fn reload_local_notes(&mut self) {
        if let Some(s) = self.subjects.get(self.selected_subject_idx) {
            self.local_notes = local_notes::scan_recent_notes(&s.local_dir, 8);
        }
    }

    pub(crate) fn reload_meta(&mut self) {
        self.subjects = self.db.list_subjects().unwrap_or_default();
        self.chests = self.db.list_chests(false).unwrap_or_default();
        self.enemies = self.db.list_nemesis(None).unwrap_or_default();
    }

    pub(crate) fn vision_enabled(&self) -> bool {
        match self.profile.settings.vision_provider.as_str() {
            "ollama" => !self.profile.settings.ollama_model.trim().is_empty(),
            "gemini" => !self.profile.settings.gemini_api_key.trim().is_empty(),
            _ => false,
        }
    }
}

impl eframe::App for ChronoLochApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_worker(ctx);
        self.poll_ipc(ctx);
        let fast_anim = self.score_tally.as_ref().map(|t| t.is_animating()).unwrap_or(false);
        ctx.request_repaint_after(if fast_anim { Duration::from_millis(33) } else { Duration::from_secs(1) });

        if !self.compact_hud {
            egui::TopBottomPanel::top("top_bar")
                .frame(
                    egui::Frame::new()
                        .fill(BG_BASE)
                        .stroke(egui::Stroke::new(1.0_f32, BORDER))
                        .inner_margin(egui::Margin::same(6)),
                )
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.colored_label(AMBER, egui::RichText::new("CHRONOLOCH").monospace().strong());
                        ui.separator();
                        for (t, label) in [
                            (Tab::Portal, "PORTAL"), (Tab::Run, "RUN"), (Tab::Chests, "CHESTS"),
                            (Tab::Nemesis, "NEMESIS"), (Tab::Relics, "SHOP"), (Tab::Stats, "STATS"), (Tab::Cfg, "CFG"),
                        ] {
                            let active = self.tab == t;
                            if ui.selectable_label(active, egui::RichText::new(label).monospace()).clicked() {
                                self.tab = t;
                            }
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("HUD").clicked() { self.toggle_hud_mode(ctx); }
                            ui.add_space(4.0);
                            let fr = if self.v3.streak.freezes_owned > 0 { format!("[F{}]", self.v3.streak.freezes_owned) } else { String::new() };
                            ui.monospace(format!("{} | {}G | STK:{:02}D{fr}", format_xp_bar(self.profile.xp, self.profile.level), self.profile.gold, self.v3.streak.current_days));
                        });
                    });
                });

            egui::TopBottomPanel::bottom("status_bar")
                .frame(
                    egui::Frame::new()
                        .fill(BG_BASE)
                        .stroke(egui::Stroke::new(1.0_f32, BORDER))
                        .inner_margin(egui::Margin::same(4)),
                )
                .show(ctx, |ui| {
                    let color = if self.status_line.starts_with("ERR") {
                        RED
                    } else if self.status_line.starts_with("OK") {
                        GREEN
                    } else {
                        TEXT_MUTED
                    };
                    ui.colored_label(color, egui::RichText::new(&self.status_line).monospace());
                });
        }

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(BG_BASE).inner_margin(egui::Margin::same(6)))
            .show(ctx, |ui| match self.tab {
                Tab::Portal => {
                    let act = render_portal(
                        ui,
                        PortalInput {
                            subjects: &self.subjects,
                            selected_subject_idx: &mut self.selected_subject_idx,
                            ranked_sources: &self.ranked_sources,
                            selected_source_ids: &mut self.selected_source_ids,
                            local_notes: &self.local_notes, mastery_list: &self.mastery_list,
                            daily_bounties: &self.daily_bounties,
                            selected_pacts: &mut self.v3.selected_pacts,
                            exam_ready: self.v3.subject_stats.exam_ready(),
                            exam_progress_label: &self.v3.subject_stats.exam_progress_label(),
                            profile: &self.profile,
                            busy: self.busy,
                            has_active_run: self.active_run.is_some(),
                        },
                    );
                    if let Some(a) = act {
                        self.handle_portal_action(a, ctx);
                    }
                }
                Tab::Run => {
                    let has_vision = self.vision_enabled();
                    let ollama_step = self.profile.settings.vision_provider == "ollama"
                        && !self.profile.settings.ollama_model.trim().is_empty();
                    let act = match &self.active_run {
                        Some((run, rooms)) => rooms.get(self.current_room_idx).and_then(|room| {
                            let dd = self.v3.double_down_room_id.as_deref() == Some(room.id.as_str());
                            render_run_hud(
                                ui,
                                RunHudInput {
                                    run, rooms, room, current_idx: self.current_room_idx,
                                    active_bag: self.active_bag.as_ref(), score_tally: self.score_tally.as_ref(),
                                    consumables: &self.v3.consumables,
                                    active_pacts: &self.v3.active_run_pacts,
                                    freeze_bonus_sec: self.v3.room_freeze_bonus_sec,
                                    double_down_active: dd,
                                    run_elapsed_sec: self.v3.run_started_at.elapsed().as_secs() as i64,
                                    ollama_step_check_ready: ollama_step,
                                    answer_input: &mut self.answer_input,
                                    room_elapsed_sec: self.room_started_at.elapsed().as_secs() as i64,
                                    show_steps: &mut self.show_steps,
                                    compact_hud: self.compact_hud,
                                    busy: self.busy,
                                    has_vision,
                                    feedback: &self.feedback,
                                    feedback_ok: self.feedback_ok,
                                },
                            )
                        }),
                        None => {
                            flat_frame().show(ui, |ui| {
                                ui.colored_label(TEXT_MUTED, "No active run. Start one from PORTAL.");
                            });
                            None
                        }
                    };
                    if let Some(a) = act {
                        self.handle_run_action(a, ctx);
                    }
                }
                Tab::Chests => {
                    if let Some(a) = render_chests(ui, &self.chests, self.busy) {
                        self.handle_chest_action(a, ctx);
                    }
                }
                Tab::Nemesis => render_nemesis(ui, &self.enemies),
                Tab::Relics => if let Some(a) = render_shop(ui, self.profile.gold, &self.owned_relics, &self.v3.consumables, self.v3.streak.freezes_owned) { self.handle_shop_action(a); },
                Tab::Stats => {
                    let sname = self.subjects.get(self.selected_subject_idx).map(|s| s.name.as_str()).unwrap_or("Subject");
                    if let Some(crate::ui::stats_view::StatsAction::SnipeWeakest) = render_stats(ui, sname, &self.v3.subject_stats, self.busy, !self.selected_source_ids.is_empty()) {
                        self.trigger_start_drill(ctx);
                    }
                }
                Tab::Debrief => match self.debrief.as_ref() {
                    Some(d) if render_debrief(ui, d) => { self.debrief = None; self.tab = Tab::Portal; }
                    None => self.tab = Tab::Portal,
                    _ => {}
                },
                Tab::Cfg => {
                    if let Some(a) = render_settings(ui, &mut self.profile.settings, &mut self.subjects) {
                        self.handle_settings_action(a, ctx);
                    }
                }
            });
    }
}
