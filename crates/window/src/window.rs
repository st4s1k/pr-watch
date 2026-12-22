use crate::app::App;
use crate::appstart::AppStart;
#[cfg(target_os = "macos")]
use crate::dock::Dock;
use crate::icon::AppIcon;
#[cfg(target_os = "macos")]
use crate::macbar::MacBar;
use crate::noprw::NoPrw;
use crate::prw::Prw;
use crate::refusal::Refusal;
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
        Self::run(|ctx| {
            let wake = Wake::of_root(ctx);
            let app_window = App::new(layout, prw(wake.clone())).with_desk(Box::new(SystemDesk));
            #[cfg(feature = "dev")]
            let app_window = {
                let mut app_window = app_window;
                app_window.state.dev_panes.enable_live();
                app_window
            };
            let app_window = Self::heard_in_the_dock(app_window, ctx);
            #[cfg(target_os = "macos")]
            let app_window = {
                let mut tray = Tray::new(Box::new(MacBar));
                tray.prepare(ctx);
                app_window.with_tray(tray)
            };
            match app {
                Some(start) => start.apply(app_window, ctx, wake),
                None => app_window,
            }
        })
    }

    pub fn refuse(refusal: Refusal) -> eframe::Result {
        Self::run(|ctx| Self::heard_in_the_dock(Self::refused(refusal), ctx))
    }

    pub fn refused(refusal: Refusal) -> App {
        App::new(PathBuf::new(), Box::new(NoPrw))
            .with_desk(Box::new(SystemDesk))
            .with_refusal(refusal)
    }

    fn run(build: impl FnOnce(&egui::Context) -> App) -> eframe::Result {
        eframe::run_native(
            "PR Watch",
            Self::options(),
            Box::new(|cc| {
                Self::setup(&cc.egui_ctx);
                Ok(Box::new(build(&cc.egui_ctx)))
            }),
        )
    }

    #[cfg(target_os = "macos")]
    fn heard_in_the_dock(app: App, ctx: &egui::Context) -> App {
        Dock::listen(app.knocks(), ctx.clone());
        app
    }

    #[cfg(not(target_os = "macos"))]
    fn heard_in_the_dock(app: App, _ctx: &egui::Context) -> App {
        app
    }
}
