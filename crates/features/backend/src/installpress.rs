use std::sync::Arc;
use std::time::Duration;

use prw_answers::refusal::Refusal;
use prw_answers::uninstall::{Removed, UninstallAsk};
use prw_install::uninstall::{Ask, Outcome, Uninstall as Removal};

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

    pub async fn uninstall_typed(
        runtime: Arc<AppRuntime>,
        ask: &UninstallAsk,
    ) -> Result<Removed, Refusal> {
        let inner = Ask {
            keep: ask.keep,
            dry: false,
            leave_app: ask.in_app,
        };
        match Self::run(Arc::clone(&runtime), inner).await {
            Ok(done) => {
                runtime.nudge();
                Ok(Removed {
                    lines: done.lines,
                    left: done.left,
                })
            }
            Err(why) => Err(Refusal::bad_input(why.to_string())),
        }
    }
}
