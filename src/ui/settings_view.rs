use eframe::egui;

use crate::db::models::{AppSettings, Subject};
use crate::ui::theme::{amber_button, flat_frame, TEXT_MUTED};

pub enum SettingsAction {
    SaveSettings,
    SaveSubject { id: String, notebook_id: String, local_dir: String },
    InstallPlugin,
    InstallDesktop,
}

pub fn render_settings(
    ui: &mut egui::Ui,
    settings: &mut AppSettings,
    subjects: &mut [Subject],
) -> Option<SettingsAction> {
    let mut action = None;

    flat_frame().show(ui, |ui| {
        ui.monospace("CONFIGURATION");
        ui.separator();

        egui::Grid::new("cfg_grid").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
            ui.monospace("COOLDOWN HOURS (1-72):");
            ui.add(egui::DragValue::new(&mut settings.cooldown_hours).range(1..=72));
            ui.end_row();

            ui.monospace("DEV BYPASS COOLDOWN:");
            ui.checkbox(&mut settings.dev_bypass_cooldown, "Allow entering locked campaign floors");
            ui.end_row();

            ui.monospace("DEFAULT LECTURE COUNT:");
            ui.add(egui::DragValue::new(&mut settings.default_lecture_count).range(1..=20));
            ui.end_row();

            ui.monospace("XOPP ORIENTATION:");
            ui.horizontal(|ui| {
                ui.radio_value(&mut settings.page_orientation, "landscape".to_string(), "A4 LANDSCAPE");
                ui.radio_value(&mut settings.page_orientation, "portrait".to_string(), "A4 PORTRAIT");
            });
            ui.end_row();

            ui.monospace("RUNS DIRECTORY:");
            ui.add(egui::TextEdit::singleline(&mut settings.runs_dir).desired_width(460.0));
            ui.end_row();

            ui.monospace("VISION PROVIDER:");
            ui.horizontal(|ui| {
                ui.radio_value(&mut settings.vision_provider, "ollama".to_string(), "OLLAMA (LOCAL)");
                ui.radio_value(&mut settings.vision_provider, "gemini".to_string(), "GEMINI API");
                ui.radio_value(&mut settings.vision_provider, "off".to_string(), "OFF");
            });
            ui.end_row();

            ui.monospace("OLLAMA URL:");
            ui.add(egui::TextEdit::singleline(&mut settings.ollama_url).desired_width(460.0));
            ui.end_row();

            ui.monospace("OLLAMA MODEL:");
            ui.add(egui::TextEdit::singleline(&mut settings.ollama_model).desired_width(460.0));
            ui.end_row();

            ui.monospace("GEMINI API KEY (OPT.):");
            ui.add(
                egui::TextEdit::singleline(&mut settings.gemini_api_key)
                    .password(true)
                    .desired_width(460.0),
            );
            ui.end_row();

            ui.monospace("OBSIDIAN VAULT DIR (OPT.):");
            ui.add(egui::TextEdit::singleline(&mut settings.obsidian_vault_dir).desired_width(460.0));
            ui.end_row();

            ui.monospace("MUTE AUDIO:");
            ui.checkbox(&mut settings.muted, "Disable procedural terminal cues");
            ui.end_row();
        });

        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if amber_button(ui, "SAVE CONFIG").clicked() {
                action = Some(SettingsAction::SaveSettings);
            }
            if ui.button("INSTALL XOPP PLUGIN").clicked() {
                action = Some(SettingsAction::InstallPlugin);
            }
            if ui.button("INSTALL DESKTOP APP").clicked() {
                action = Some(SettingsAction::InstallDesktop);
            }
            ui.colored_label(
                TEXT_MUTED,
                "Shortcuts: Ctrl+Alt+Return (check) | Ctrl+Alt+H (hint) | Ctrl+Alt+R (retreat)",
            );
        });
    });

    ui.add_space(4.0);
    flat_frame().show(ui, |ui| {
        ui.monospace("NOTEBOOKLM SUBJECT MAPPINGS");
        ui.separator();
        for s in subjects.iter_mut() {
            ui.monospace(s.name.to_uppercase());
            ui.horizontal(|ui| {
                ui.monospace("NB ID:");
                ui.add(egui::TextEdit::singleline(&mut s.notebook_id).desired_width(300.0));
                ui.monospace("DIR:");
                ui.add(egui::TextEdit::singleline(&mut s.local_dir).desired_width(340.0));
                if ui.button("SAVE").clicked() {
                    action = Some(SettingsAction::SaveSubject {
                        id: s.id.clone(),
                        notebook_id: s.notebook_id.clone(),
                        local_dir: s.local_dir.clone(),
                    });
                }
            });
            ui.separator();
        }
    });

    action
}
