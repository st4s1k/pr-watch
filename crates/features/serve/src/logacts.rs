use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use prw_core::{clock, open};
use serde_json::json;

use crate::app::App;
use crate::error::Read;

pub struct LogActs;

impl LogActs {
    fn said(ok: bool, message: String) -> Response {
        let code = if ok {
            StatusCode::OK
        } else {
            StatusCode::CONFLICT
        };
        (code, Json(json!({"ok": ok, "message": message}))).into_response()
    }

    fn shown(result: Result<(), prw_core::OpenError>, ok: String) -> Response {
        match result {
            Ok(()) => Self::said(true, ok),
            Err(why) => Self::said(false, why.to_string()),
        }
    }

    pub fn reveal_log(app: &App, name: &str) -> Response {
        if app.lan {
            return Self::said(
                false,
                "The logs are on the computer: open them there".into(),
            );
        }
        let Some(file) = prw_activity::lines::LogFile {
            state_dir: &app.shared.state_dir,
            name,
        }
        .path() else {
            return Self::said(false, "which log? events or errors".into());
        };
        Self::shown(open::reveal(&file), format!("Showing {}", file.display()))
    }

    pub fn reveal_logs(app: &App) -> Response {
        if app.lan {
            return Self::said(
                false,
                "The logs are on the computer: open them there".into(),
            );
        }
        let folder = app.shared.state_dir.logs();
        Self::shown(
            open::path(&folder),
            format!("Logs folder open: {}", folder.display()),
        )
    }

    pub fn support_bundle(app: &App) -> Response {
        let shared = &app.shared;
        let made = shared.reader().and_then(|conn| {
            prw_activity::bundle::Bundle {
                state_dir: &shared.state_dir,
                conn: &conn,
            }
            .make(clock::now())
            .map_err(Read::from)
        });
        match made {
            Err(why) => Self::said(false, why.to_string()),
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
                Self::said(true, format!("Support bundle saved on the computer: {name}{shown}. It has the logs and errors, tokens blanked out: attach it to a bug report."))
            }
        }
    }
}
