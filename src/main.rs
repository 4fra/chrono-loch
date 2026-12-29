use chrono_loch::db::Database;
use chrono_loch::ui::app::ChronoLochApp;
use eframe::egui;

fn main() -> eframe::Result<()> {
    let db = Database::open_default().expect("failed to initialize ChronoLoch SQLite database");
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("ChronoLoch")
            .with_inner_size([1080.0, 720.0])
            .with_min_inner_size([320.0, 240.0]),
        ..Default::default()
    };
    eframe::run_native(
        "ChronoLoch",
        options,
        Box::new(move |cc| Ok(Box::new(ChronoLochApp::new(cc, db)))),
    )
}
