//! What the first run's pages need from the server: the first check (the check loop checks once and the steps it kept
//! are read), the built-in presets and the coffee line, both beside the page's folder.
use std::path::PathBuf;
use std::sync::Arc;

use prw_pages::Setup;
use serde_json::json;

use crate::app::App;

/// The install folder: the page's folder is `dashboard/` in it.
fn install_dir(app: &App) -> PathBuf {
    app.shared
        .pages
        .parent()
        .map_or_else(PathBuf::new, PathBuf::from)
}

pub fn setup(app: &App) -> Setup {
    let (watcher, state_dir) = (app.shared.watcher.clone(), app.shared.state_dir.clone());
    Setup {
        first_check: Arc::new(move || {
            let (watcher, state_dir) = (watcher.clone(), state_dir.clone());
            Box::pin(async move {
                let said = watcher.check_now().await;
                json!({
                    "ok": said["ok"], "message": said["message"],
                    "steps": prw_loop::check_steps(&state_dir),
                })
            })
        }),
        presets: install_dir(app)
            .join("presets")
            .join("default-presets.json"),
        support: install_dir(app).join("support.json"),
    }
}
