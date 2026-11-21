// The native window: its start, and the setup of its look.
use crate::app::App;
use crate::fonts::SystemFont;
use crate::prw::Prw;
use eframe::egui;
use prw_ui::theme;
use std::path::PathBuf;

pub struct Window;

impl Window {
    /// Sets the context up: the system font, the look and the SVG loader for the icons
    pub fn setup(ctx: &egui::Context) {
        SystemFont::install(ctx);
        theme::install(ctx, &theme::SPRING_NIGHT);
        egui_extras::install_image_loaders(ctx);
    }

    /// Opens the window with the layout kept in `layout`, and runs it until it closes
    pub fn open(layout: PathBuf, prw: Box<dyn Prw>) -> eframe::Result {
        let options = eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_title("PR Watch")
                .with_inner_size([1600.0, 900.0])
                .with_min_inner_size([800.0, 500.0]),
            ..Default::default()
        };
        eframe::run_native(
            "PR Watch",
            options,
            Box::new(|cc| {
                Self::setup(&cc.egui_ctx);
                Ok(Box::new(App::new(layout, prw)))
            }),
        )
    }
}
