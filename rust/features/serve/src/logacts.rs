//! The page's buttons for the logs: show one log's file, show the logs folder, make the support bundle. The system's
//! opener is prw-core's open adapter; from the phone nothing opens on the computer.
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use prw_core::{clock, open, paths};
use serde_json::{json, Value};

use crate::app::App;

fn said(ok: bool, message: String) -> Response {
    let code = if ok {
        StatusCode::OK
    } else {
        StatusCode::CONFLICT
    };
    (code, Json(json!({"ok": ok, "message": message}))).into_response()
}

fn shown(result: Result<(), String>, ok: String) -> Response {
    match result {
        Ok(()) => said(true, ok),
        Err(why) => said(false, why),
    }
}

/// `reveal-log {"name": "events"}`: that log's file, shown where it lives.
pub fn reveal_log(app: &App, request: &Value) -> Response {
    if app.lan {
        return said(
            false,
            "The logs are on the computer: open them there".into(),
        );
    }
    let name = request["name"].as_str().unwrap_or_default();
    let Some(file) = prw_activity::logs::file_of(&app.shared.state_dir, name) else {
        return said(false, "which log? events or errors".into());
    };
    shown(open::reveal(&file), format!("Showing {}", file.display()))
}

/// `reveal-logs`: the logs folder.
pub fn reveal_logs(app: &App) -> Response {
    if app.lan {
        return said(
            false,
            "The logs are on the computer: open them there".into(),
        );
    }
    let folder = paths::logs(&app.shared.state_dir);
    shown(
        open::path(&folder),
        format!("Logs folder open: {}", folder.display()),
    )
}

/// `support-bundle`: a zip of the logs, the records and config.json with its tokens blanked.
pub fn support_bundle(app: &App) -> Response {
    let shared = &app.shared;
    let made = shared
        .reader()
        .and_then(|conn| prw_activity::bundle::make(&shared.state_dir, &conn, clock::now()));
    match made {
        Err(why) => said(false, why),
        Ok(file) => {
            let name = file
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let shown = if !app.lan && open::reveal(&file).is_ok() {
                ", shown"
            } else {
                ""
            };
            said(true, format!("Support bundle saved on the computer: {name}{shown}. It has the logs and errors, tokens blanked out: attach it to a bug report."))
        }
    }
}
