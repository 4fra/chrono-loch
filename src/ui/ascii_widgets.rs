use std::time::Instant;

use eframe::egui;

use crate::db::models::{Room, RoomKind};
use crate::game::scoring::xp_for_level;
use crate::ui::theme::{AMBER, GREEN, RED, TEXT_MUTED};

#[derive(Debug, Clone)]
pub struct ScoreTally {
    pub started_at: Instant,
    pub room_label: String,
    pub base_xp: i64,
    pub grade: String,
    pub grade_mult: f64,
    pub combo_mult: f64,
    pub relic_mult: f64,
    pub final_xp: i64,
    pub final_gold: i64,
}

impl ScoreTally {
    pub fn progress(&self) -> f32 {
        (self.started_at.elapsed().as_secs_f32() / 0.85).clamp(0.0, 1.0)
    }

    pub fn is_animating(&self) -> bool {
        self.progress() < 1.0
    }
}

pub fn ascii_bar(current: i64, max: i64, width: usize) -> String {
    if width == 0 {
        return String::new();
    }
    let ratio = if max <= 0 {
        0.0
    } else {
        (current as f64 / max as f64).clamp(0.0, 1.0)
    };
    let filled = (ratio * width as f64).round() as usize;
    let mut s = String::with_capacity(width + 2);
    s.push('[');
    for i in 0..width {
        s.push(if i < filled { '#' } else { '-' });
    }
    s.push(']');
    s
}

pub fn xp_into_current_level(mut xp: i64, level: i64) -> (i64, i64) {
    for l in 1..level {
        xp -= xp_for_level(l);
    }
    (xp.max(0), xp_for_level(level))
}

pub fn format_xp_bar(xp: i64, level: i64) -> String {
    let (cur, need) = xp_into_current_level(xp, level);
    format!("L{:02} {} {}/{}", level, ascii_bar(cur, need, 10), cur, need)
}

pub fn render_run_map(ui: &mut egui::Ui, rooms: &[Room], current_idx: usize) {
    ui.horizontal_wrapped(|ui| {
        for (i, r) in rooms.iter().enumerate() {
            if i > 0 {
                ui.colored_label(TEXT_MUTED, egui::RichText::new("==").monospace());
            }
            let (marker, col) = if r.status == "cleared" {
                (r.grade.as_deref().unwrap_or("OK"), GREEN)
            } else if r.status == "retreated" {
                ("X", RED)
            } else if i == current_idx {
                (">", AMBER)
            } else if r.kind == RoomKind::Boss {
                ("B", RED)
            } else {
                (" ", TEXT_MUTED)
            };
            let short = match r.kind {
                RoomKind::Warmup => "WRM",
                RoomKind::Crossroads => "CRD",
                RoomKind::Sprint => "SPR",
                RoomKind::Altar => "ALT",
                RoomKind::Mystery => "MYS",
                RoomKind::Nemesis => "NEM",
                RoomKind::Miniboss => "MNB",
                RoomKind::Boss => "BOSS",
                RoomKind::Disarm => "DSM",
                RoomKind::Spark => "SPK",
                RoomKind::Drill => "DRL",
                RoomKind::Exam => "EXM",
            };
            let txt = format!("[{marker} {:02} {short}]", r.room_index);
            let rt = egui::RichText::new(txt).monospace().color(col);
            ui.label(if i == current_idx { rt.strong() } else { rt });
        }
    });
}

pub fn render_score_tally(ui: &mut egui::Ui, tally: &ScoreTally) {
    let p = tally.progress();
    let shown_xp = ((tally.final_xp as f32) * p).round() as i64;
    let shown_gold = ((tally.final_gold as f32) * p).round() as i64;
    let line = format!(
        "TALLY {} | BASE {} x {}({:.2}) x CMB({:.2}) x REL({:.2}) => +{} XP +{}G",
        tally.room_label,
        tally.base_xp,
        tally.grade,
        tally.grade_mult,
        tally.combo_mult,
        tally.relic_mult,
        shown_xp,
        shown_gold
    );
    ui.colored_label(GREEN, egui::RichText::new(line).monospace().strong());
}

pub fn render_consumables_bar(
    ui: &mut egui::Ui,
    consumables: &[(String, i64)],
    enabled: bool,
    double_down_active: bool,
) -> Option<String> {
    use crate::game::consumables::{quantity_of, CONSUMABLE_CATALOG};
    let mut used = None;
    let has_any = CONSUMABLE_CATALOG.iter().any(|c| quantity_of(consumables, c.id) > 0);
    if !has_any && !double_down_active {
        return None;
    }
    ui.horizontal_wrapped(|ui| {
        ui.colored_label(TEXT_MUTED, egui::RichText::new("USE:").monospace());
        for def in CONSUMABLE_CATALOG {
            let qty = quantity_of(consumables, def.id);
            if qty > 0 {
                let short = match def.id {
                    "time_freeze" => "FREEZE",
                    "shield_patch" => "PATCH",
                    "reroll" => "REROLL",
                    "double_down" => "2X",
                    _ => def.name,
                };
                if ui
                    .add_enabled(enabled, egui::Button::new(format!("{short} x{qty}")))
                    .on_hover_text(def.effect)
                    .clicked()
                {
                    used = Some(def.id.to_string());
                }
            }
        }
        if double_down_active {
            ui.colored_label(AMBER, egui::RichText::new("[2X ARMED]").monospace().strong());
        }
    });
    used
}
