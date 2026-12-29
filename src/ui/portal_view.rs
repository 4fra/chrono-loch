use std::collections::HashSet;

use chrono::Utc;
use eframe::egui;

use crate::db::models::{PlayerProfile, Subject};
use crate::game::cooldowns::floor_lock_remaining_sec;
use crate::sources::lecture_ranker::RankedSource;
use crate::sources::local_notes::LocalNote;
use crate::ui::theme::{amber_button, flat_frame, fmt_hms, AMBER, GREEN, RED, TEXT_MUTED};

pub struct PortalInput<'a> {
    pub subjects: &'a [Subject],
    pub selected_subject_idx: &'a mut usize,
    pub ranked_sources: &'a [RankedSource],
    pub selected_source_ids: &'a mut HashSet<String>,
    pub local_notes: &'a [LocalNote],
    pub profile: &'a PlayerProfile,
    pub busy: bool,
    pub has_active_run: bool,
}

pub enum PortalAction {
    RefreshSources,
    StartCampaign,
    StartArena,
    ResumeRun,
    SubjectChanged,
}

pub fn render_portal(ui: &mut egui::Ui, inp: PortalInput<'_>) -> Option<PortalAction> {
    let mut action = None;
    let now = Utc::now();

    flat_frame().show(ui, |ui| {
        ui.horizontal(|ui| {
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
        });
    });

    let Some(subject) = inp.subjects.get(*inp.selected_subject_idx) else {
        ui.label("No subjects configured.");
        return action;
    };

    ui.add_space(4.0);
    flat_frame().show(ui, |ui| {
        let lock_sec = floor_lock_remaining_sec(subject, inp.profile.settings.dev_bypass_cooldown, now);
        ui.horizontal(|ui| {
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
                ui.colored_label(
                    GREEN,
                    egui::RichText::new("GATE OPEN").monospace().strong(),
                );
            }
        });

        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let can_campaign = !inp.busy && lock_sec == 0 && !inp.selected_source_ids.is_empty();
            if ui
                .add_enabled(
                    can_campaign,
                    egui::Button::new(
                        egui::RichText::new("[ENTER] START CAMPAIGN RUN")
                            .monospace()
                            .color(if can_campaign { AMBER } else { TEXT_MUTED })
                            .strong(),
                    ),
                )
                .clicked()
            {
                action = Some(PortalAction::StartCampaign);
            }

            let can_arena = !inp.busy && !inp.selected_source_ids.is_empty();
            if ui.add_enabled(can_arena, egui::Button::new("ARENA PRACTICE")).clicked() {
                action = Some(PortalAction::StartArena);
            }

            if inp.has_active_run && amber_button(ui, "RESUME ACTIVE RUN").clicked() {
                action = Some(PortalAction::ResumeRun);
            }
        });
    });

    if !inp.profile.active_curses.is_empty() {
        ui.add_space(4.0);
        flat_frame().show(ui, |ui| {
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
        ui.monospace(format!(
            "SOURCES (NLM) — SELECTED {}/{}",
            inp.selected_source_ids.len(),
            inp.ranked_sources.len()
        ));
        ui.separator();
        if inp.ranked_sources.is_empty() {
            ui.colored_label(TEXT_MUTED, "Press REFRESH NLM to load latest lecture sources.");
        } else {
            egui::ScrollArea::vertical().max_height(240.0).show(ui, |ui| {
                for src in inp.ranked_sources {
                    let mut checked = inp.selected_source_ids.contains(&src.id);
                    let meta = format!(
                        "{}  {}",
                        src.parsed_date.as_deref().unwrap_or("----------"),
                        src.title
                    );
                    if ui.checkbox(&mut checked, egui::RichText::new(meta).monospace()).changed() {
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
            ui.monospace(format!("LOCAL NOTES ({})", subject.local_dir));
            ui.separator();
            for n in inp.local_notes.iter().take(6) {
                ui.colored_label(TEXT_MUTED, egui::RichText::new(&n.file_name).monospace());
            }
        });
    }

    action
}
