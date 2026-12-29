use eframe::egui;

use crate::db::v2_models::DebriefSummary;
use crate::ui::theme::{amber_button, flat_frame, AMBER, GREEN, RED, TEXT_MUTED};

pub fn render_debrief(ui: &mut egui::Ui, d: &DebriefSummary) -> bool {
    let mut done = false;
    flat_frame().show(ui, |ui| {
        ui.set_min_width(ui.available_width() - 16.0);
        ui.colored_label(
            AMBER,
            egui::RichText::new(format!(
                "=== RUN DEBRIEF // {} ({}) ===",
                d.subject_name.to_uppercase(),
                d.mode_label.to_uppercase()
            ))
            .monospace()
            .strong(),
        );
        ui.separator();

        if d.leveled_up {
            ui.colored_label(
                GREEN,
                egui::RichText::new(format!(">>> LEVEL UP! REACHED LEVEL {:02} <<<", d.new_level))
                    .monospace()
                    .strong(),
            );
            ui.add_space(4.0);
        }

        ui.monospace(format!("ROOMS CLEARED:  {}/{}", d.rooms_cleared, d.total_rooms));
        ui.monospace(format!("BAG BASE LOOT:  +{} XP  |  +{}G", d.base_xp, d.base_gold));
        if d.shield_broken {
            ui.colored_label(
                RED,
                egui::RichText::new("SHIELD BREAK:   bonus multiplier lost (base loot preserved)")
                    .monospace(),
            );
        } else {
            ui.colored_label(
                GREEN,
                egui::RichText::new(format!("DEPTH MULT:     x{:.2}", d.multiplier)).monospace(),
            );
        }
        ui.separator();
        ui.colored_label(
            AMBER,
            egui::RichText::new(format!("FINAL PAYOUT:   +{} XP  |  +{}G", d.final_xp, d.final_gold))
                .monospace()
                .strong(),
        );

        if let Some(ref chest) = d.dropped_chest {
            ui.colored_label(
                GREEN,
                egui::RichText::new(format!("LOOT DROP:      {chest}")).monospace(),
            );
        }
        if let Some(hrs) = d.gate_lock_hours {
            ui.colored_label(
                RED,
                egui::RichText::new(format!("NEXT FLOOR GATE: LOCKED ({hrs}H)")).monospace(),
            );
        }
        ui.colored_label(
            TEXT_MUTED,
            egui::RichText::new(format!("HEAT PACTS:     {}", d.pact_summary)).monospace(),
        );
        ui.colored_label(
            AMBER,
            egui::RichText::new(format!("DAILY STREAK:   {:02}D", d.streak_days)).monospace(),
        );
        ui.colored_label(
            TEXT_MUTED,
            egui::RichText::new(format!("OBSIDIAN EXP:   {}", d.obsidian_export_note)).monospace(),
        );
        ui.colored_label(
            TEXT_MUTED,
            egui::RichText::new(format!("NLM SYNC:       {}", d.nlm_sync_note)).monospace(),
        );

        ui.add_space(8.0);
        if amber_button(ui, "RETURN TO PORTAL").clicked() {
            done = true;
        }
    });
    done
}
