use chrono::{DateTime, Utc};
use eframe::egui;

use crate::db::models::NemesisEnemy;
use crate::ui::theme::{flat_frame, fmt_hms, GREEN, RED, TEXT_MUTED};

pub fn render_nemesis(ui: &mut egui::Ui, enemies: &[NemesisEnemy]) {
    let now = Utc::now();
    flat_frame().show(ui, |ui| {
        ui.monospace(format!("NEMESIS BESTIARY ({} RECORDS)", enemies.len()));
        ui.separator();
        if enemies.is_empty() {
            ui.colored_label(TEXT_MUTED, "No nemesis enemies recorded. Retreated/failed rooms appear here.");
            return;
        }

        egui::ScrollArea::vertical().show(ui, |ui| {
            egui::Grid::new("nemesis_grid")
                .striped(true)
                .spacing([12.0, 4.0])
                .show(ui, |ui| {
                    ui.monospace("ID / NAME");
                    ui.monospace("SUBJ");
                    ui.monospace("TIER");
                    ui.monospace("LOSS");
                    ui.monospace("STATUS / DUE");
                    ui.end_row();

                    for n in enemies {
                        ui.monospace(&n.rpg_name);
                        ui.monospace(n.subject_id.to_uppercase());
                        ui.monospace(format!("T{}", n.tier));
                        ui.monospace(format!("{}", n.losses));
                        if n.defeated_at.is_some() {
                            ui.colored_label(GREEN, egui::RichText::new("DEFEATED").monospace());
                        } else if let Ok(due) = DateTime::parse_from_rfc3339(&n.due_at) {
                            let rem = due.with_timezone(&Utc).signed_duration_since(now).num_seconds();
                            if rem <= 0 {
                                ui.colored_label(RED, egui::RichText::new("DUE NOW (2X)").monospace().strong());
                            } else {
                                ui.monospace(fmt_hms(rem));
                            }
                        } else {
                            ui.monospace("?");
                        }
                        ui.end_row();
                    }
                });
        });
    });
}
