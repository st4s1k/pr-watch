use prw_core::open::Target;
use prw_types::clock;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::error::Read;
use crate::runtime::AppRuntime;

pub struct LogActs;

impl LogActs {
    fn said(ok: bool, message: &str) -> (u16, Value) {
        let code = if ok { 200 } else { 409 };
        (code, json!({"ok": ok, "message": message}))
    }

    fn shown(result: Result<(), prw_core::OpenError>, ok: &str) -> (u16, Value) {
        match result {
            Ok(()) => Self::said(true, ok),
            Err(why) => Self::said(false, &why.to_string()),
        }
    }

    pub fn reveal_log(state_dir: &StateDir, name: &str) -> (u16, Value) {
        let Some(file) = prw_activity::lines::LogFile { state_dir, name }.path() else {
            return Self::said(false, "which log? events or errors");
        };
        Self::shown(
            Target(&file).reveal(),
            &format!("Showing {}", file.display()),
        )
    }

    pub fn reveal_logs(state_dir: &StateDir) -> (u16, Value) {
        let folder = state_dir.logs();
        Self::shown(
            Target(&folder).open(),
            &format!("Logs folder open: {}", folder.display()),
        )
    }

    pub fn support_bundle(runtime: &AppRuntime) -> (u16, Value) {
        let made = runtime.reader().and_then(|conn| {
            prw_activity::bundle::Bundle {
                state_dir: &runtime.state_dir,
                conn: &conn,
            }
            .make(clock::now())
            .map_err(Read::from)
        });
        match made {
            Err(why) => Self::said(false, &why.to_string()),
            Ok(file) => {
                let name = file
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let shown = Target(&file).reveal().is_ok();
                Self::said(
                    true,
                    &prw_core::support::SupportBundle::saved_line(&name, shown),
                )
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/logacts.rs"]
mod tests;
