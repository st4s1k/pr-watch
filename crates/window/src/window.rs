use crate::app::App;
use crate::appstart::AppStart;
#[cfg(target_os = "macos")]
use crate::dock::Dock;
use crate::icon::AppIcon;
#[cfg(target_os = "macos")]
use crate::macbar::MacBar;
use crate::prw::Prw;
use crate::systemdesk::SystemDesk;
#[cfg(target_os = "macos")]
use crate::tray::Tray;
use crate::wake::Wake;
use eframe::egui;
use prw_ui::fonts::SystemFont;
use prw_ui::theme;
use std::path::PathBuf;

pub struct Window;

impl Window {
    pub fn setup(ctx: &egui::Context) {
        SystemFont::install(ctx);
        theme::install(ctx, &theme::SPRING_NIGHT);
        egui_extras::install_image_loaders(ctx);
    }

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
                let app_window =
                    App::new(layout, prw(wake.clone())).with_desk(Box::new(SystemDesk));
                #[cfg(feature = "dev")]
                let app_window = {
                    let mut app_window = app_window;
                    app_window.state.dev_panes.enable_live();
                    app_window
                };
                #[cfg(target_os = "macos")]
                let app_window = {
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
