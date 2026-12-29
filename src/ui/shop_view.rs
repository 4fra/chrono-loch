use eframe::egui;

use crate::game::relics::{can_equip_more, equipped_count, MAX_EQUIPPED_RELICS, RELIC_CATALOG};
use crate::ui::theme::{amber_button, flat_frame, AMBER, GREEN, TEXT_MUTED};

pub enum ShopAction {
    Buy(String),
    ToggleEquip(String),
}

pub fn render_shop(
    ui: &mut egui::Ui,
    gold: i64,
    owned: &[(String, bool)],
) -> Option<ShopAction> {
    let mut action = None;
    let eq_count = equipped_count(owned);

    flat_frame().show(ui, |ui| {
        ui.set_min_width(ui.available_width() - 16.0);
        ui.horizontal(|ui| {
            ui.colored_label(
                AMBER,
                egui::RichText::new(format!("RELICS // EQUIPPED {eq_count}/{MAX_EQUIPPED_RELICS}"))
                    .monospace()
                    .strong(),
            );
            ui.separator();
            ui.monospace(format!("TREASURY: {gold}G"));
        });
        ui.separator();

        egui::Grid::new("relics_grid")
            .striped(true)
            .spacing([14.0, 6.0])
            .show(ui, |ui| {
                ui.monospace("RELIC");
                ui.monospace("EFFECT");
                ui.monospace("COST");
                ui.monospace("ACTION");
                ui.end_row();

                for def in RELIC_CATALOG {
                    let state = owned.iter().find(|(id, _)| id == def.id);
                    ui.colored_label(AMBER, egui::RichText::new(def.name).monospace().strong());
                    ui.monospace(def.effect);
                    ui.monospace(format!("{}G", def.cost_gold));

                    match state {
                        None => {
                            let afford = gold >= def.cost_gold;
                            let btn = egui::Button::new(format!("BUY {}G", def.cost_gold));
                            if ui.add_enabled(afford, btn).clicked() {
                                action = Some(ShopAction::Buy(def.id.to_string()));
                            }
                        }
                        Some((_, true)) => {
                            ui.horizontal(|ui| {
                                ui.colored_label(GREEN, egui::RichText::new("[ON]").monospace().strong());
                                if ui.button("UNEQUIP").clicked() {
                                    action = Some(ShopAction::ToggleEquip(def.id.to_string()));
                                }
                            });
                        }
                        Some((_, false)) => {
                            let can_eq = can_equip_more(owned);
                            if can_eq {
                                if amber_button(ui, "EQUIP").clicked() {
                                    action = Some(ShopAction::ToggleEquip(def.id.to_string()));
                                }
                            } else {
                                ui.colored_label(TEXT_MUTED, egui::RichText::new("SLOTS FULL").monospace());
                            }
                        }
                    }
                    ui.end_row();
                }
            });
    });

    action
}
