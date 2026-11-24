// The native window: its start, and the setup of its look.
use crate::app::App;
use crate::appstart::AppStart;
#[cfg(target_os = "macos")]
use crate::dock::Dock;
use crate::fonts::SystemFont;
use crate::icon::AppIcon;
#[cfg(target_os = "macos")]
use crate::macbar::MacBar;
use crate::prw::Prw;
#[cfg(target_os = "macos")]
use crate::tray::Tray;
use crate::wake::Wake;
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

    /// Native window options: title, size, and app icon.
    pub fn options() -> eframe::NativeOptions {
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_title("PR Watch")
                .with_inner_size([1600.0, 900.0])
                .with_min_inner_size([800.0, 500.0])
                .with_icon(AppIcon::window_icon()),
            ..Default::default()
        }
    }

    /// Opens the window with the layout kept in `layout`, and runs it until it closes. `app`: it is the PR Watch app (`prw window
    /// --app`), which starts the dashboard, stops everything at Quit and opens at login.
    pub fn open(
        layout: PathBuf,
        prw: impl FnOnce(Wake) -> Box<dyn Prw>,
        app: Option<AppStart>,
    ) -> eframe::Result {
        eframe::run_native(
            "PR Watch",
            Self::options(),
            Box::new(|cc| {
                Self::setup(&cc.egui_ctx);
                let wake = Wake::of_root(&cc.egui_ctx);
                let app_window = App::new(layout, prw(wake.clone()));
                #[cfg(target_os = "macos")]
                let app_window = {
                    // a click on the Dock icon or a launch shows the window again after its close hid it; Cmd-Q runs Quit
                    Dock::listen(app_window.knocks(), cc.egui_ctx.clone());
                    app_window.with_tray(Tray::new(Box::new(MacBar)))
                };
                Ok(Box::new(match app {
                    Some(start) => start.apply(app_window, &cc.egui_ctx, wake),
                    None => app_window,
                }))
            }),
        )
    }
}
