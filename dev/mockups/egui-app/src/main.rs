// The window: opens the app with the layout saved last time (see `layout_file`); `App::on_exit` saves it again.
use eframe::egui;
use prw_egui_mockup::app::App;
use std::path::PathBuf;

/// The saved layout: `$PRW_EGUI_LAYOUT`, else a file under ~/.pr-watch-dev/mockups/
fn layout_file() -> Option<PathBuf> {
    if let Some(file) = std::env::var_os("PRW_EGUI_LAYOUT") {
        return Some(file.into());
    }
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))?;
    Some(PathBuf::from(home).join(".pr-watch-dev/mockups/egui-app-layout.json"))
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("PR Watch")
            .with_inner_size([1600.0, 900.0])
            .with_min_inner_size([800.0, 500.0]),
        ..Default::default()
    };
    eframe::run_native(
        "prw-egui-mockup",
        options,
        Box::new(|cc| {
            prw_egui_mockup::setup(&cc.egui_ctx);
            Ok(Box::new(App::new(layout_file())))
        }),
    )
}
