use eframe::egui;

use crate::game::stats::SubjectStats;
use crate::ui::ascii_widgets::ascii_bar;
use crate::ui::theme::{amber_button, flat_frame, AMBER, GREEN, RED, TEXT_MUTED};

pub enum StatsAction {
    SnipeWeakest,
}

pub fn render_stats(
    ui: &mut egui::Ui,
    subject_name: &str,
    stats: &SubjectStats,
    busy: bool,
    has_sources: bool,
) -> Option<StatsAction> {
    let mut action = None;
    let full_w = ui.available_width();

    flat_frame().show(ui, |ui| {
        ui.set_min_width(full_w - 16.0);
        ui.colored_label(
            AMBER,
            egui::RichText::new(format!("STATS // {}", subject_name.to_uppercase()))
                .monospace()
                .strong(),
        );
        ui.separator();

        ui.horizontal_wrapped(|ui| {
            ui.monospace(format!("ATTEMPTS: {}", stats.total_attempts));
            ui.separator();
            ui.monospace(format!("CLEARS: {}", stats.total_clears));
            ui.separator();
            let acc_col = if stats.accuracy_pct >= 70 { GREEN } else if stats.accuracy_pct >= 40 { AMBER } else { RED };
            ui.colored_label(acc_col, egui::RichText::new(format!("ACC: {}%", stats.accuracy_pct)).monospace().strong());
            ui.separator();
            ui.monospace(format!("S-RANK: {}%", stats.s_rank_pct));
            ui.separator();
            ui.colored_label(
                if stats.exam_ready() { GREEN } else { TEXT_MUTED },
                egui::RichText::new(format!("EXAM: {}/{}", stats.exam_ready_lectures, stats.exam_required_lectures)).monospace(),
            );
        });
    });

    ui.add_space(4.0);
    flat_frame().show(ui, |ui| {
        ui.set_min_width(full_w - 16.0);
        ui.monospace("GRADE DISTRIBUTION");
        ui.separator();
        let max_g = stats.grade_counts.iter().map(|(_, c)| *c).max().unwrap_or(1).max(1) as i64;
        for (label, count) in &stats.grade_counts {
            let col = match label.as_str() {
                "S" | "A" => GREEN,
                "FAIL" => RED,
                _ => AMBER,
            };
            let bar = ascii_bar(*count as i64, max_g, 16);
            ui.colored_label(col, egui::RichText::new(format!("{label:4} {bar} {count}")).monospace());
        }
    });

    ui.add_space(4.0);
    flat_frame().show(ui, |ui| {
        ui.set_min_width(full_w - 16.0);
        ui.monospace("TOP MISTAKES (LAST 7D / ALL)");
        ui.separator();
        if stats.top_mistakes.is_empty() {
            ui.colored_label(TEXT_MUTED, "No recorded mistake tags yet. Keep solving.");
        } else {
            let max_m = stats.top_mistakes.iter().map(|(_, c)| *c).max().unwrap_or(1).max(1) as i64;
            for (tag, count) in &stats.top_mistakes {
                let bar = ascii_bar(*count as i64, max_m, 14);
                ui.colored_label(RED, egui::RichText::new(format!("{tag:18} {bar} {count}")).monospace());
            }
        }
    });

    ui.add_space(4.0);
    flat_frame().show(ui, |ui| {
        ui.set_min_width(full_w - 16.0);
        let focus = stats.weakest_focus.as_deref().unwrap_or("general review");
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(AMBER, egui::RichText::new(format!("WEAKEST FOCUS: {focus}")).monospace().strong());
            ui.separator();
            let can_drill = !busy && has_sources;
            let btn_lbl = "[SNIPE WEAKEST (3-ROOM DRILL)]";
            let resp = if can_drill {
                amber_button(ui, btn_lbl)
            } else {
                ui.add_enabled(false, egui::Button::new(btn_lbl))
                    .on_disabled_hover_text("Select NLM sources in PORTAL first.")
            };
            if resp.clicked() {
                action = Some(StatsAction::SnipeWeakest);
            }
        });
    });

    action
}
