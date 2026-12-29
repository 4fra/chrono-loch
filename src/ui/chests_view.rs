use chrono::Utc;
use eframe::egui;

use crate::db::models::Chest;
use crate::game::cooldowns::{chest_remaining_sec, MAX_CHEST_SLOTS};
use crate::ui::theme::{amber_button, flat_frame, fmt_hms, GREEN, TEXT_MUTED};

pub enum ChestsAction {
    OpenChest(String),
    DisarmChest(String),
}

pub fn render_chests(ui: &mut egui::Ui, chests: &[Chest], busy: bool) -> Option<ChestsAction> {
    let mut action = None;
    let now = Utc::now();

    flat_frame().show(ui, |ui| {
        ui.monospace(format!("CHEST SLOTS ({}/{MAX_CHEST_SLOTS})", chests.len()));
        ui.separator();

        if chests.is_empty() {
            ui.colored_label(TEXT_MUTED, "No locked chests. Clear a Campaign Floor Boss to drop one.");
            return;
        }

        for chest in chests {
            let rem = chest_remaining_sec(chest, now);
            ui.horizontal(|ui| {
                ui.monospace(format!("{:6}", chest.rarity.as_str().to_uppercase()));
                ui.separator();
                ui.monospace(format!("{:10}", chest.subject_id.to_uppercase()));
                ui.separator();
                if rem == 0 {
                    ui.colored_label(GREEN, egui::RichText::new("READY").monospace().strong());
                    if amber_button(ui, "OPEN").clicked() {
                        action = Some(ChestsAction::OpenChest(chest.id.clone()));
                    }
                } else {
                    ui.monospace(format!("LOCK {}", fmt_hms(rem)));
                    if ui
                        .add_enabled(!busy, egui::Button::new("DISARM (3M)"))
                        .clicked()
                    {
                        action = Some(ChestsAction::DisarmChest(chest.id.clone()));
                    }
                }
            });
            ui.separator();
        }
    });

    action
}
