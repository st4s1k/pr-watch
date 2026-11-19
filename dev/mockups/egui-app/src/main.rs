// The window: on a desktop it opens with the layout saved last time (see `layout_file`); `App::on_exit` saves it again.
// In a browser (wasm32, built by Trunk, see index.html) it draws into the page's canvas and saves no layout.
#[cfg(not(target_arch = "wasm32"))]
use eframe::egui;
#[cfg(not(target_arch = "wasm32"))]
use prw_egui_mockup::app::App;
#[cfg(not(target_arch = "wasm32"))]
use std::path::PathBuf;

/// The saved layout: `$PRW_EGUI_LAYOUT`, else a file under ~/.pr-watch-dev/mockups/
#[cfg(not(target_arch = "wasm32"))]
fn layout_file() -> Option<PathBuf> {
    if let Some(file) = std::env::var_os("PRW_EGUI_LAYOUT") {
        return Some(file.into());
    }
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))?;
    Some(PathBuf::from(home).join(".pr-watch-dev/mockups/egui-app-layout.json"))
}

#[cfg(not(target_arch = "wasm32"))]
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

#[cfg(target_arch = "wasm32")]
fn main() {
    use eframe::wasm_bindgen::JsCast as _;
    wasm_bindgen_futures::spawn_local(async {
        let canvas = eframe::web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.get_element_by_id("the_canvas_id"))
            .and_then(|e| e.dyn_into::<eframe::web_sys::HtmlCanvasElement>().ok())
            .expect("index.html has no canvas with id the_canvas_id");
        let started = eframe::WebRunner::new()
            .start(
                canvas,
                eframe::WebOptions::default(),
                Box::new(|cc| {
                    prw_egui_mockup::setup(&cc.egui_ctx);
                    Ok(Box::new(prw_egui_mockup::app::App::new(None)))
                }),
            )
            .await;
        if let Err(e) = started {
            panic!("the window did not start: {e:?}");
        }
    });
}
