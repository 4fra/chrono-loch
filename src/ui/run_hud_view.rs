use std::path::Path;

use eframe::egui;

use crate::db::models::{Room, RoomKind, Run};
use crate::game::scoring::{combo_rank, is_room_finalized};
use crate::ui::theme::{amber_button, flat_frame, fmt_ms, AMBER, GREEN, RED, TEXT_MUTED};

pub struct RunHudInput<'a> {
    pub run: &'a Run,
    pub room: &'a Room,
    pub total_rooms: usize,
    pub answer_input: &'a mut String,
    pub room_elapsed_sec: i64,
    pub show_steps: &'a mut bool,
    pub compact_hud: bool,
    pub busy: bool,
    pub has_vision: bool,
    pub feedback: &'a str,
    pub feedback_ok: Option<bool>,
}

pub enum RunHudAction {
    PickCrossroads(usize),
    CheckSympy,
    CheckVision,
    RequestHint,
    Retreat,
    OpenXopp,
    RedrawCard,
    NextRoom,
    CompleteRun,
    ToggleHud,
}

pub fn render_run_hud(ui: &mut egui::Ui, inp: RunHudInput<'_>) -> Option<RunHudAction> {
    let mut action = None;
    let shields: String = (0..inp.run.hp_max)
        .map(|i| if i < inp.run.hp_current { '#' } else { '-' })
        .collect();
    let remaining = (inp.room.time_limit_sec - inp.room_elapsed_sec).max(0);
    let room_locked = is_room_finalized(&inp.room.status);
    let controls_enabled = !inp.busy && !room_locked;
    let full_w = ui.available_width();

    // 1. Always-visible status strip.
    flat_frame().show(ui, |ui| {
        ui.set_min_width(full_w - 18.0);
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(
                AMBER,
                egui::RichText::new(format!(
                    "RM {:02}/{:02} {}",
                    inp.room.room_index,
                    inp.total_rooms,
                    inp.room.kind.label()
                ))
                .monospace()
                .strong(),
            );
            ui.separator();
            ui.monospace(format!("HP [{shields}]"));
            ui.separator();
            ui.monospace(format!("CMB {}", combo_rank(inp.run.combo_score)));
            ui.separator();
            let t_color = if remaining == 0 { RED } else { AMBER };
            ui.colored_label(t_color, egui::RichText::new(fmt_ms(remaining)).monospace().strong());
            if room_locked {
                ui.separator();
                let tag = if inp.room.status == "cleared" { "[CLEARED]" } else { "[RETREATED]" };
                let tag_col = if inp.room.status == "cleared" { GREEN } else { RED };
                ui.colored_label(tag_col, egui::RichText::new(tag).monospace().strong());
            }
            if inp.compact_hud && ui.button("HUB").clicked() {
                action = Some(RunHudAction::ToggleHud);
            }
        });
    });

    ui.add_space(4.0);
    if inp.room.kind == RoomKind::Crossroads && inp.room.status == "choice_pending" {
        flat_frame().show(ui, |ui| {
            ui.set_min_width(full_w - 18.0);
            ui.monospace("CROSSROADS — SELECT 1 OF 3 ROOMS:");
            ui.separator();
            for (idx, opt) in inp.room.crossroads_options.iter().enumerate() {
                ui.horizontal(|ui| {
                    let lbl = format!("[{}] {} — {}", idx + 1, opt.kind.label(), opt.title);
                    if amber_button(ui, &lbl).clicked() {
                        action = Some(RunHudAction::PickCrossroads(idx));
                    }
                    ui.colored_label(TEXT_MUTED, fmt_ms(opt.time_limit_sec));
                });
            }
        });
        return action;
    }

    // 2. Always-visible pinned action bar (never pushed off-screen by card height).
    flat_frame().show(ui, |ui| {
        ui.set_min_width(full_w - 18.0);
        ui.horizontal(|ui| {
            ui.monospace("ANS:");
            let reserve = if inp.compact_hud { 90.0 } else { 190.0 };
            let input_w = (ui.available_width() - reserve).clamp(110.0, 420.0);
            let resp = ui.add(
                egui::TextEdit::singleline(inp.answer_input)
                    .hint_text(if inp.room.expected_units.is_empty() {
                        "e.g. x^2/2"
                    } else {
                        "e.g. 9.81 m/s^2"
                    })
                    .desired_width(input_w)
                    .font(egui::TextStyle::Monospace),
            );
            let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if (ui.add_enabled(controls_enabled, egui::Button::new(egui::RichText::new("CHECK").color(if controls_enabled { AMBER } else { TEXT_MUTED }).strong().monospace())).clicked() || enter) && controls_enabled {
                action = Some(RunHudAction::CheckSympy);
            }
            if inp.has_vision
                && ui.add_enabled(controls_enabled, egui::Button::new("VISION")).clicked()
            {
                action = Some(RunHudAction::CheckVision);
            }
        });

        ui.horizontal_wrapped(|ui| {
            if ui.add_enabled(controls_enabled, egui::Button::new("HINT -20G")).clicked() {
                action = Some(RunHudAction::RequestHint);
            }
            if ui.button(if *inp.show_steps { "HIDE STEPS" } else { "STEPS" }).clicked() {
                *inp.show_steps = !*inp.show_steps;
            }
            if ui.add_enabled(controls_enabled, egui::Button::new("RETREAT")).clicked() {
                action = Some(RunHudAction::Retreat);
            }
            if ui.button("OPEN XOPP").clicked() {
                action = Some(RunHudAction::OpenXopp);
            }
            if !inp.compact_hud && ui.add_enabled(!inp.busy, egui::Button::new("REDRAW")).clicked() {
                action = Some(RunHudAction::RedrawCard);
            }
            if room_locked {
                let is_last = inp.room.room_index as usize >= inp.total_rooms;
                let lbl = if is_last { "FINISH RUN" } else { "NEXT ROOM" };
                if amber_button(ui, lbl).clicked() {
                    action = Some(if is_last {
                        RunHudAction::CompleteRun
                    } else {
                        RunHudAction::NextRoom
                    });
                }
            }
        });
    });

    ui.add_space(4.0);
    // 3. Scrollable task card, feedback, hints, and steps.
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            flat_frame().show(ui, |ui| {
                let inner_w = (full_w - 24.0).max(200.0);
                ui.set_min_width(inner_w);

                let card_exists = !inp.room.card_png_path.is_empty()
                    && Path::new(&inp.room.card_png_path).exists();
                if !inp.compact_hud && card_exists {
                    let uri = format!("file://{}", inp.room.card_png_path);
                    ui.add(
                        egui::Image::new(uri)
                            .maintain_aspect_ratio(true)
                            .max_width(inner_w)
                            .max_height(320.0),
                    );
                } else {
                    ui.monospace(egui::RichText::new(&inp.room.title).strong());
                    if !inp.compact_hud {
                        ui.label(&inp.room.prompt_markdown);
                        if !inp.room.latex_display.trim().is_empty() {
                            ui.colored_label(
                                TEXT_MUTED,
                                egui::RichText::new(&inp.room.latex_display).monospace(),
                            );
                        }
                    }
                }

                if !inp.feedback.is_empty() {
                    ui.separator();
                    let col = match inp.feedback_ok {
                        Some(true) => GREEN,
                        Some(false) => RED,
                        None => TEXT_MUTED,
                    };
                    ui.colored_label(col, egui::RichText::new(inp.feedback).monospace());
                }
                if inp.room.hints_used > 0 {
                    ui.separator();
                    for (i, h) in inp.room.hints.iter().take(inp.room.hints_used as usize).enumerate() {
                        ui.colored_label(
                            AMBER,
                            egui::RichText::new(format!("H{}: {h}", i + 1)).monospace(),
                        );
                    }
                }
                if *inp.show_steps && !inp.room.solution_steps.is_empty() {
                    ui.separator();
                    for (i, s) in inp.room.solution_steps.iter().enumerate() {
                        ui.colored_label(
                            TEXT_MUTED,
                            egui::RichText::new(format!("{}. {s}", i + 1)).monospace(),
                        );
                    }
                }
            });
        });

    action
}
