use std::path::Path;

use eframe::egui;

use crate::db::models::{Room, RoomKind, Run, RunMode};
use crate::db::v2_models::RunBag;
use crate::game::{bag, pacts, v3_runs};
use crate::game::scoring::{can_view_steps, combo_rank, is_room_finalized};
use crate::ui::ascii_widgets::{render_consumables_bar, render_run_map, render_score_tally, ScoreTally};
use crate::ui::theme::{amber_button, flat_frame, fmt_ms, AMBER, GREEN, RED, TEXT_MUTED};

pub struct RunHudInput<'a> {
    pub run: &'a Run,
    pub rooms: &'a [Room],
    pub room: &'a Room,
    pub current_idx: usize,
    pub active_bag: Option<&'a RunBag>,
    pub score_tally: Option<&'a ScoreTally>,
    pub consumables: &'a [(String, i64)],
    pub active_pacts: &'a [String],
    pub freeze_bonus_sec: i64,
    pub double_down_active: bool,
    pub run_elapsed_sec: i64,
    pub ollama_step_check_ready: bool,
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
    StepCheck,
    UseConsumable(String),
    RequestHint,
    Retreat,
    OpenXopp,
    RedrawCard,
    NextRoom,
    CashOut,
    CompleteRun,
    ToggleHud,
}

pub fn render_run_hud(ui: &mut egui::Ui, inp: RunHudInput<'_>) -> Option<RunHudAction> {
    let mut action = None;
    let total_rooms = inp.rooms.len();
    let shields: String = (0..inp.run.hp_max)
        .map(|i| if i < inp.run.hp_current { '#' } else { '-' })
        .collect();
    let is_exam = inp.run.mode == RunMode::Exam;
    let remaining = if is_exam {
        (v3_runs::EXAM_TOTAL_TIME_SEC + inp.freeze_bonus_sec - inp.run_elapsed_sec).max(0)
    } else {
        (inp.room.time_limit_sec + inp.freeze_bonus_sec - inp.room_elapsed_sec).max(0)
    };
    let no_hints = is_exam || pacts::has_pact(inp.active_pacts, "no_hints");
    let no_retreat = pacts::has_pact(inp.active_pacts, "no_retreat");
    let room_locked = is_room_finalized(&inp.room.status);
    let steps_unlocked = can_view_steps(&inp.room.status);
    let controls_enabled = !inp.busy && !room_locked;
    let is_boss = matches!(inp.room.kind, RoomKind::Boss | RoomKind::Exam);
    let full_w = ui.available_width();
    let bag_xp = inp.active_bag.map(|b| b.base_xp).unwrap_or(inp.run.xp_earned);
    let bag_gold = inp.active_bag.map(|b| b.base_gold).unwrap_or(inp.run.gold_earned);
    let mult = inp.active_bag.map(|b| b.multiplier).unwrap_or(1.00);
    let cleared_cnt = inp.rooms.iter().filter(|r| r.status == "cleared").count();
    let next_mult = bag::next_multiplier(cleared_cnt);

    // 1. Status + Run Map + Boss Alert strip.
    flat_frame().show(ui, |ui| {
        ui.set_min_width(full_w - 18.0);
        if is_boss && !room_locked {
            ui.colored_label(
                RED,
                egui::RichText::new(format!(
                    "!! FLOOR {:02} BOSS // STAKES x2.00 + CHEST !!",
                    inp.run.floor_number
                ))
                .monospace()
                .strong(),
            );
        }
        if !inp.compact_hud {
            render_run_map(ui, inp.rooms, inp.current_idx);
        }
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(
                if is_boss { RED } else { AMBER },
                egui::RichText::new(format!("RM {:02}/{:02} {}", inp.room.room_index, total_rooms, inp.room.kind.label()))
                    .monospace()
                    .strong(),
            );
            ui.separator();
            ui.monospace(format!("HP [{shields}]"));
            ui.separator();
            ui.monospace(format!("CMB {}", combo_rank(inp.run.combo_score)));
            ui.separator();
            ui.monospace(format!("BAG +{bag_xp}XP +{bag_gold}G x{mult:.2}"));
            ui.separator();
            let pulse = remaining <= 30 && (inp.room_elapsed_sec % 2 == 0);
            let t_color = if remaining == 0 || pulse { RED } else { AMBER };
            let t_lbl = if is_exam { format!("EXAM {}", fmt_ms(remaining)) } else { fmt_ms(remaining) };
            ui.colored_label(t_color, egui::RichText::new(t_lbl).monospace().strong());
            if !inp.active_pacts.is_empty() {
                ui.separator();
                ui.colored_label(RED, egui::RichText::new(format!("PACT:{}", inp.active_pacts.len())).monospace());
            }
            if room_locked {
                ui.separator();
                let (tag, col) = if inp.room.status == "cleared" { ("[CLEARED]", GREEN) } else { ("[RETREATED]", RED) };
                ui.colored_label(col, egui::RichText::new(tag).monospace().strong());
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

    // 2. Pinned action bar (always visible).
    flat_frame().show(ui, |ui| {
        ui.set_min_width(full_w - 18.0);
        ui.horizontal(|ui| {
            ui.monospace("ANS:");
            let reserve = if inp.compact_hud { 90.0 } else { 190.0 };
            let input_w = (ui.available_width() - reserve).clamp(110.0, 420.0);
            let resp = ui.add(
                egui::TextEdit::singleline(inp.answer_input)
                    .hint_text(if inp.room.expected_units.is_empty() { "e.g. x^2/2" } else { "e.g. 9.81 m/s^2" })
                    .desired_width(input_w)
                    .font(egui::TextStyle::Monospace),
            );
            let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let chk_txt = egui::RichText::new("CHECK").color(if controls_enabled { AMBER } else { TEXT_MUTED }).strong().monospace();
            if (ui.add_enabled(controls_enabled, egui::Button::new(chk_txt)).clicked() || enter) && controls_enabled {
                action = Some(RunHudAction::CheckSympy);
            }
            if inp.has_vision && ui.add_enabled(controls_enabled, egui::Button::new("VISION")).clicked() {
                action = Some(RunHudAction::CheckVision);
            }
        });

        ui.horizontal_wrapped(|ui| {
            if ui.add_enabled(controls_enabled && !no_hints, egui::Button::new("HINT -20G")).clicked() {
                action = Some(RunHudAction::RequestHint);
            }
            if inp.ollama_step_check_ready
                && ui.add_enabled(controls_enabled && !no_hints, egui::Button::new("STEP CHECK -10G")).clicked()
            {
                action = Some(RunHudAction::StepCheck);
            }
            let steps_label = if !steps_unlocked {
                "STEPS [LOCKED]"
            } else if *inp.show_steps {
                "HIDE STEPS"
            } else {
                "STEPS"
            };
            let steps_btn = ui
                .add_enabled(steps_unlocked, egui::Button::new(steps_label))
                .on_disabled_hover_text("Clear or retreat the room to reveal full solution steps.");
            if steps_btn.clicked() {
                *inp.show_steps = !*inp.show_steps;
            }
            if ui.add_enabled(controls_enabled && !no_retreat, egui::Button::new("RETREAT")).clicked() {
                action = Some(RunHudAction::Retreat);
            }
            if ui.button("OPEN XOPP").clicked() {
                action = Some(RunHudAction::OpenXopp);
            }
            if !inp.compact_hud && ui.add_enabled(!inp.busy, egui::Button::new("REDRAW")).clicked() {
                action = Some(RunHudAction::RedrawCard);
            }
            if room_locked {
                let is_last = inp.room.room_index as usize >= total_rooms;
                if is_last {
                    if amber_button(ui, "FINISH RUN").clicked() {
                        action = Some(RunHudAction::CompleteRun);
                    }
                } else {
                    if amber_button(ui, &format!("PUSH DEEPER -> x{next_mult:.2}")).clicked() {
                        action = Some(RunHudAction::NextRoom);
                    }
                    if ui.button("CASH OUT").clicked() {
                        action = Some(RunHudAction::CashOut);
                    }
                }
            }
        });
        if let Some(item_id) = render_consumables_bar(ui, inp.consumables, controls_enabled, inp.double_down_active) {
            action = Some(RunHudAction::UseConsumable(item_id));
        }
    });

    ui.add_space(4.0);
    // 3. Scrollable Quest Card + Score Tally + feedback + hints + steps.
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        flat_frame().show(ui, |ui| {
            let inner_w = (full_w - 24.0).max(200.0);
            ui.set_min_width(inner_w);

            let card_exists = !inp.room.card_png_path.is_empty() && Path::new(&inp.room.card_png_path).exists();
            if !inp.compact_hud && card_exists {
                ui.add(
                    egui::Image::new(format!("file://{}", inp.room.card_png_path))
                        .maintain_aspect_ratio(true)
                        .max_width(inner_w)
                        .max_height(300.0),
                );
            } else {
                ui.monospace(egui::RichText::new(&inp.room.title).strong());
            }

            if let Some(tally) = inp.score_tally {
                ui.separator();
                render_score_tally(ui, tally);
            }
            if !inp.feedback.is_empty() {
                ui.separator();
                let col = match inp.feedback_ok { Some(true) => GREEN, Some(false) => RED, None => TEXT_MUTED };
                ui.colored_label(col, egui::RichText::new(inp.feedback).monospace());
            }
            if inp.room.hints_used > 0 {
                ui.separator();
                for (i, h) in inp.room.hints.iter().take(inp.room.hints_used as usize).enumerate() {
                    ui.colored_label(AMBER, egui::RichText::new(format!("H{}: {h}", i + 1)).monospace());
                }
            }
            if steps_unlocked && *inp.show_steps && !inp.room.solution_steps.is_empty() {
                ui.separator();
                for (i, s) in inp.room.solution_steps.iter().enumerate() {
                    ui.colored_label(TEXT_MUTED, egui::RichText::new(format!("{}. {s}", i + 1)).monospace());
                }
            }
        });
    });

    action
}
