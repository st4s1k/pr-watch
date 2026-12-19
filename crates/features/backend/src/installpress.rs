use std::sync::Arc;
use std::time::Duration;

use prw_install::uninstall::{Ask, Outcome, Uninstall as Removal};
use serde_json::{json, Value};

use crate::error::Uninstall;
use crate::runtime::AppRuntime;

pub struct InstallPress;

impl InstallPress {
    pub async fn run(runtime: Arc<AppRuntime>, ask: Ask) -> Result<Outcome, Uninstall> {
        let (dir, parts) = (runtime.state_dir.clone(), Arc::clone(&runtime.parts));
        let done = tokio::task::spawn_blocking(move || {
            Removal::new(&dir, parts.sessions(), parts.tokens(), &ask).run()
        })
        .await??;
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_secs(1)).await;
            runtime.request_quit();
        });
        Ok(done)
    }

    pub async fn uninstall(runtime: Arc<AppRuntime>, request: &Value) -> (u16, Value) {
        if request["preview"] == json!(true) {
            return (200, json!({"ok": true, "holds": [], "errors": []}));
        }
        let ask = Ask {
            keep: request["keep"]
                .as_bool()
                .unwrap_or(!request["purge"].as_bool().unwrap_or(false)),
            dry: false,
            leave_app: request["inApp"] == json!(true),
        };
        match Self::run(runtime, ask).await {
            Ok(done) => (
                200,
                json!({
                    "ok": true,
                    "lines": done.lines,
                    "left": done.left,
                    "nothingLeft": done.left.is_empty(),
                }),
            ),
            Err(why) => (400, json!({"ok": false, "lines": [why.to_string()]})),
        }
    }
}
