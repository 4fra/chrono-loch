use eframe::egui;

use crate::game::consumables::{quantity_of, CONSUMABLE_CATALOG, MAX_STREAK_FREEZES, STREAK_FREEZE_COST};
use crate::game::relics::{can_equip_more, equipped_count, MAX_EQUIPPED_RELICS, RELIC_CATALOG};
use crate::ui::theme::{amber_button, flat_frame, AMBER, GREEN, TEXT_MUTED};

pub enum ShopAction {
    Buy(String),
    ToggleEquip(String),
    BuyConsumable(String),
    BuyStreakFreeze,
}

pub fn render_shop(
    ui: &mut egui::Ui,
    gold: i64,
    owned: &[(String, bool)],
    consumables: &[(String, i64)],
    freezes_owned: i64,
) -> Option<ShopAction> {
    let mut action = None;
    let eq_count = equipped_count(owned);
    let full_w = ui.available_width();

    flat_frame().show(ui, |ui| {
        ui.set_min_width(full_w - 16.0);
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

    ui.add_space(4.0);
    flat_frame().show(ui, |ui| {
        ui.set_min_width(full_w - 16.0);
        ui.colored_label(AMBER, egui::RichText::new("CONSUMABLES & STREAK PROTECTION").monospace().strong());
        ui.separator();

        egui::Grid::new("consumables_grid")
            .striped(true)
            .spacing([14.0, 6.0])
            .show(ui, |ui| {
                ui.monospace("ITEM");
                ui.monospace("EFFECT");
                ui.monospace("OWNED");
                ui.monospace("ACTION");
                ui.end_row();

                for def in CONSUMABLE_CATALOG {
                    let qty = quantity_of(consumables, def.id);
                    ui.colored_label(AMBER, egui::RichText::new(def.name).monospace().strong());
                    ui.monospace(def.effect);
                    ui.monospace(format!("x{qty}"));
                    let afford = gold >= def.cost_gold;
                    if ui.add_enabled(afford, egui::Button::new(format!("BUY {}G", def.cost_gold))).clicked() {
                        action = Some(ShopAction::BuyConsumable(def.id.to_string()));
                    }
                    ui.end_row();
                }

                ui.colored_label(AMBER, egui::RichText::new("STREAK FREEZE").monospace().strong());
                ui.monospace("Protects daily streak if 1 UTC day is missed");
                ui.monospace(format!("{freezes_owned}/{MAX_STREAK_FREEZES}"));
                let can_buy = gold >= STREAK_FREEZE_COST && freezes_owned < MAX_STREAK_FREEZES;
                let lbl = if freezes_owned >= MAX_STREAK_FREEZES {
                    "MAXED".to_string()
                } else {
                    format!("BUY {STREAK_FREEZE_COST}G")
                };
                if ui.add_enabled(can_buy, egui::Button::new(lbl)).clicked() {
                    action = Some(ShopAction::BuyStreakFreeze);
                }
                ui.end_row();
            });
    });

    action
}
