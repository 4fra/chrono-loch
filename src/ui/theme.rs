use eframe::egui::{self, Color32, CornerRadius, FontId, Shadow, Stroke, TextStyle, Visuals};

// Strict 100% OG utilitarian dark palette: flat surfaces, sharp 1px rules, 0px radius.
pub const BG_BASE: Color32 = Color32::from_rgb(12, 12, 13);
pub const BG_PANEL: Color32 = Color32::from_rgb(20, 20, 22);
pub const BG_INPUT: Color32 = Color32::from_rgb(28, 28, 32);
pub const BORDER: Color32 = Color32::from_rgb(56, 56, 62);
pub const BORDER_STRONG: Color32 = Color32::from_rgb(92, 92, 102);
pub const TEXT: Color32 = Color32::from_rgb(228, 228, 231);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(139, 139, 148);
pub const AMBER: Color32 = Color32::from_rgb(212, 167, 44);
pub const GREEN: Color32 = Color32::from_rgb(74, 222, 128);
pub const RED: Color32 = Color32::from_rgb(248, 113, 113);

pub fn apply_utilitarian_theme(ctx: &egui::Context) {
    let mut visuals = Visuals::dark();
    visuals.window_corner_radius = CornerRadius::ZERO;
    visuals.menu_corner_radius = CornerRadius::ZERO;
    visuals.window_shadow = Shadow::NONE;
    visuals.popup_shadow = Shadow::NONE;
    visuals.panel_fill = BG_BASE;
    visuals.window_fill = BG_PANEL;
    visuals.extreme_bg_color = BG_INPUT;
    visuals.faint_bg_color = BG_PANEL;
    visuals.override_text_color = Some(TEXT);
    visuals.window_stroke = Stroke::new(1.0_f32, BORDER_STRONG);
    visuals.selection.bg_fill = Color32::from_rgb(66, 54, 22);
    visuals.selection.stroke = Stroke::new(1.0_f32, AMBER);

    let set_widget = |w: &mut egui::style::WidgetVisuals, fill: Color32, stroke: Color32| {
        w.bg_fill = fill;
        w.weak_bg_fill = fill;
        w.bg_stroke = Stroke::new(1.0_f32, stroke);
        w.fg_stroke = Stroke::new(1.0_f32, TEXT);
        w.corner_radius = CornerRadius::ZERO;
        w.expansion = 0.0;
    };
    set_widget(&mut visuals.widgets.noninteractive, BG_PANEL, BORDER);
    set_widget(&mut visuals.widgets.inactive, BG_INPUT, BORDER);
    set_widget(&mut visuals.widgets.hovered, Color32::from_rgb(38, 38, 44), AMBER);
    set_widget(&mut visuals.widgets.active, Color32::from_rgb(48, 42, 24), AMBER);
    set_widget(&mut visuals.widgets.open, BG_INPUT, BORDER_STRONG);

    let mut style = (*ctx.style()).clone();
    style.visuals = visuals;
    style.spacing.item_spacing = egui::vec2(6.0, 5.0);
    style.spacing.button_padding = egui::vec2(8.0, 4.0);
    style.spacing.window_margin = egui::Margin::same(8);
    style.text_styles.insert(TextStyle::Body, FontId::proportional(13.0));
    style.text_styles.insert(TextStyle::Button, FontId::monospace(12.0));
    style.text_styles.insert(TextStyle::Monospace, FontId::monospace(12.0));
    style.text_styles.insert(TextStyle::Heading, FontId::monospace(15.0));
    style.text_styles.insert(TextStyle::Small, FontId::monospace(11.0));
    ctx.set_style(style);
}

pub fn fmt_hms(total_sec: i64) -> String {
    let s = total_sec.max(0);
    format!("{:02}:{:02}:{:02}", s / 3600, (s % 3600) / 60, s % 60)
}

pub fn fmt_ms(total_sec: i64) -> String {
    let s = total_sec.max(0);
    format!("{:02}:{:02}", s / 60, s % 60)
}

pub fn flat_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(BG_PANEL)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .corner_radius(CornerRadius::ZERO)
        .inner_margin(egui::Margin::same(8))
}

pub fn amber_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(egui::RichText::new(label).color(AMBER).strong().monospace())
            .fill(BG_INPUT)
            .stroke(Stroke::new(1.0_f32, AMBER))
            .corner_radius(CornerRadius::ZERO),
    )
}
