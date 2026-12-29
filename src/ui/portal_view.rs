use std::collections::HashSet;

use chrono::Utc;
use eframe::egui;

use crate::db::models::{PlayerProfile, Subject};
use crate::db::v2_models::{DailyBounty, LectureMastery};
use crate::game::{bounties, cooldowns, mastery, pacts};
use crate::sources::lecture_ranker::RankedSource;
use crate::sources::local_notes::LocalNote;
use crate::ui::ascii_widgets::ascii_bar;
use crate::ui::theme::{amber_button, flat_frame, fmt_hms, AMBER, GREEN, RED, TEXT_MUTED};

pub struct PortalInput<'a> {
    pub subjects: &'a [Subject],
    pub selected_subject_idx: &'a mut usize,
    pub ranked_sources: &'a [RankedSource],
    pub selected_source_ids: &'a mut HashSet<String>,
    pub local_notes: &'a [LocalNote],
    pub mastery_list: &'a [LectureMastery],
    pub daily_bounties: &'a [DailyBounty],
    pub selected_pacts: &'a mut HashSet<String>,
    pub exam_ready: bool,
    pub exam_progress_label: &'a str,
    pub profile: &'a PlayerProfile,
    pub busy: bool,
    pub has_active_run: bool,
}

pub enum PortalAction {
    RefreshSources,
    SyncNlm,
    StartCampaign,
    StartArena,
    StartSpark,
    StartExam,
    ResumeRun,
    SubjectChanged,
    ClaimBounty(String),
}

pub fn render_portal(ui: &mut egui::Ui, inp: PortalInput<'_>) -> Option<PortalAction> {
    let mut action = None;
    let now = Utc::now();
    let full_w = ui.available_width();

    flat_frame().show(ui, |ui| {
        ui.set_min_width(full_w - 16.0);
        ui.horizontal_wrapped(|ui| {
            ui.monospace("SUBJECT:");
            for (idx, subj) in inp.subjects.iter().enumerate() {
                let selected = idx == *inp.selected_subject_idx;
                let text = format!("[{}] {}", if selected { "X" } else { " " }, subj.name.to_uppercase());
                if ui.selectable_label(selected, egui::RichText::new(text).monospace()).clicked()
                    && idx != *inp.selected_subject_idx
                {
                    *inp.selected_subject_idx = idx;
                    action = Some(PortalAction::SubjectChanged);
                }
            }
            ui.separator();
            if ui.add_enabled(!inp.busy, egui::Button::new("REFRESH NLM")).clicked() {
                action = Some(PortalAction::RefreshSources);
            }
            if ui.add_enabled(!inp.busy, egui::Button::new("SYNC NLM")).clicked() {
                action = Some(PortalAction::SyncNlm);
            }
        });
    });

    let Some(subject) = inp.subjects.get(*inp.selected_subject_idx) else {
        ui.label("No subjects configured.");
        return action;
    };

    ui.add_space(4.0);
    flat_frame().show(ui, |ui| {
        ui.set_min_width(full_w - 16.0);
        let lock_sec = floor_lock_remaining_sec(subject, inp.profile.settings.dev_bypass_cooldown, now);
        ui.horizontal_wrapped(|ui| {
            ui.monospace(format!("FLOOR {:02}", subject.current_floor));
            ui.separator();
            ui.monospace(format!("STABILITY {}%", subject.stability_pct));
            ui.separator();
            if lock_sec > 0 {
                ui.colored_label(
                    RED,
                    egui::RichText::new(format!("GATE LOCKED // {}", fmt_hms(lock_sec))).monospace().strong(),
                );
            } else {
                ui.colored_label(GREEN, egui::RichText::new("GATE OPEN").monospace().strong());
            }
        });

        ui.add_space(3.0);
        ui.horizontal_wrapped(|ui| {
            let can_campaign = !inp.busy && lock_sec == 0 && !inp.selected_source_ids.is_empty();
            if ui
                .add_enabled(
                    can_campaign,
                    egui::Button::new(
                        egui::RichText::new("[ENTER] START CAMPAIGN")
                            .monospace()
                            .color(if can_campaign { AMBER } else { TEXT_MUTED })
                            .strong(),
                    ),
                )
                .clicked()
            {
                action = Some(PortalAction::StartCampaign);
            }
            let can_any = !inp.busy && !inp.selected_source_ids.is_empty();
            if ui.add_enabled(can_any, egui::Button::new("ARENA PRACTICE")).clicked() {
                action = Some(PortalAction::StartArena);
            }
            if ui.add_enabled(can_any, egui::Button::new("1-MIN SPARK")).clicked() {
                action = Some(PortalAction::StartSpark);
            }
            let can_exam = can_any && (inp.exam_ready || inp.profile.settings.dev_bypass_cooldown);
            let exam_btn = ui
                .add_enabled(can_exam, egui::Button::new("EXAM BOSS (6 RM / 45M)"))
                .on_disabled_hover_text(inp.exam_progress_label);
            if exam_btn.clicked() {
                action = Some(PortalAction::StartExam);
            }
            if inp.has_active_run && amber_button(ui, "RESUME ACTIVE RUN").clicked() {
                action = Some(PortalAction::ResumeRun);
            }
        });

        ui.add_space(3.0);
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(TEXT_MUTED, egui::RichText::new("HEAT PACTS:").monospace());
            for def in pacts::PACT_CATALOG {
                let mut on = inp.selected_pacts.contains(def.id);
                if ui.checkbox(&mut on, egui::RichText::new(format!("{} {}", def.name, def.bonus_label)).monospace()).changed() {
                    if on { inp.selected_pacts.insert(def.id.to_string()); } else { inp.selected_pacts.remove(def.id); }
                }
            }
            if !inp.selected_pacts.is_empty() {
                let list: Vec<String> = inp.selected_pacts.iter().cloned().collect();
                let (xm, gm) = pacts::compute_multipliers(&list);
                ui.colored_label(AMBER, egui::RichText::new(format!("-> XP x{xm:.2} G x{gm:.2}")).monospace().strong());
            }
        });
    });

    if !inp.daily_bounties.is_empty() {
        ui.add_space(4.0);
        flat_frame().show(ui, |ui| {
            ui.set_min_width(full_w - 16.0);
            ui.monospace("DAILY BOUNTIES");
            ui.separator();
            for b in inp.daily_bounties {
                ui.horizontal(|ui| {
                    let bar = ascii_bar(b.progress, b.target, 3);
                    let reward = if let Some(ref c) = b.reward_chest {
                        format!("{} CHEST", c.to_uppercase())
                    } else if b.reward_gold > 0 {
                        format!("+{}G", b.reward_gold)
                    } else {
                        format!("+{} XP", b.reward_xp)
                    };
                    let col = if b.claimed { TEXT_MUTED } else if bounties::can_claim(b) { GREEN } else { AMBER };
                    ui.colored_label(
                        col,
                        egui::RichText::new(format!("{bar} {}/{} {} -> {reward}", b.progress, b.target, b.label))
                            .monospace(),
                    );
                    if b.claimed {
                        ui.colored_label(TEXT_MUTED, egui::RichText::new("[DONE]").monospace());
                    } else if bounties::can_claim(b) && amber_button(ui, "CLAIM").clicked() {
                        action = Some(PortalAction::ClaimBounty(b.id.clone()));
                    }
                });
            }
        });
    }

    if !inp.profile.active_curses.is_empty() {
        ui.add_space(4.0);
        flat_frame().show(ui, |ui| {
            ui.set_min_width(full_w - 16.0);
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(RED, egui::RichText::new("CURSES:").monospace().strong());
                for c in &inp.profile.active_curses {
                    ui.monospace(format!("[{} ({}/3)]", c.label, c.clean_streak));
                }
            });
        });
    }

    ui.add_space(4.0);
    flat_frame().show(ui, |ui| {
        ui.set_min_width(full_w - 16.0);
        ui.monospace(format!(
            "SOURCES (NLM) — SELECTED {}/{}",
            inp.selected_source_ids.len(),
            inp.ranked_sources.len()
        ));
        ui.separator();
        if inp.ranked_sources.is_empty() {
            ui.colored_label(TEXT_MUTED, "Press REFRESH NLM to load latest lecture sources.");
        } else {
            egui::ScrollArea::vertical().max_height(210.0).show(ui, |ui| {
                for src in inp.ranked_sources {
                    let mut checked = inp.selected_source_ids.contains(&src.id);
                    let m = inp.mastery_list.iter().find(|x| x.source_id == src.id);
                    let pct = m.map(|x| x.mastery_pct).unwrap_or(0);
                    let rust = m.map(|x| mastery::is_rusted(x, now)).unwrap_or(false);
                    let line = format!(
                        "{}  {:42} {} {:3}%{}",
                        src.parsed_date.as_deref().unwrap_or("----------"),
                        src.title.chars().take(42).collect::<String>(),
                        ascii_bar(pct, 100, 5),
                        pct,
                        if rust { " [RUST]" } else { "" }
                    );
                    if ui.checkbox(&mut checked, egui::RichText::new(line).monospace()).changed() {
                        if checked {
                            inp.selected_source_ids.insert(src.id.clone());
                        } else {
                            inp.selected_source_ids.remove(&src.id);
                        }
                    }
                }
            });
        }
    });

    if !inp.local_notes.is_empty() {
        ui.add_space(4.0);
        flat_frame().show(ui, |ui| {
            ui.set_min_width(full_w - 16.0);
            ui.monospace(format!("LOCAL NOTES ({})", subject.local_dir));
            ui.separator();
            for n in inp.local_notes.iter().take(4) {
                ui.colored_label(TEXT_MUTED, egui::RichText::new(&n.file_name).monospace());
            }
        });
    }

    action
}

fn floor_lock_remaining_sec(subj: &Subject, dev_bypass: bool, now: chrono::DateTime<chrono::Utc>) -> i64 {
    cooldowns::floor_lock_remaining_sec(subj, dev_bypass, now)
}
