use std::sync::Arc;
use std::time::Duration;

use prw_answers::refusal::Refusal;
use prw_answers::uninstall::{AppFate, Removed, UninstallAsk};
use prw_install::sharedapp::SharedApp;
use prw_install::uninstall::{Ask, Outcome, Uninstall as Removal};
use prw_types::statedir::StateDir;

use crate::error::Uninstall;
use crate::runtime::AppRuntime;

pub struct InstallPress;

impl InstallPress {
    pub fn app_after_uninstall(state_dir: &StateDir) -> AppFate {
        SharedApp::after_uninstall(state_dir)
    }

    pub async fn run(runtime: Arc<AppRuntime>, ask: Ask) -> Result<Outcome, Uninstall> {
        let (dir, parts) = (runtime.state_dir.clone(), Arc::clone(&runtime.parts));
        let leave_app = ask.leave_app;
        let keep = ask.keep;
        if !keep && !ask.dry {
            let check_dir = dir.clone();
            runtime
                .spawn_beside(move || prw_install::purge::Purge::new(&check_dir).refuse())
                .await??;
            runtime.shutdown("uninstall").await;
            prw_core::log::Logs::new(&dir).silence();
        }
        let done = runtime
            .spawn_beside(move || Removal::new(&dir, parts.sessions(), parts.tokens(), &ask).run())
            .await??;
        if !leave_app {
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_secs(1)).await;
                runtime.request_quit();
            });
        }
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
                if ask.keep {
                    runtime.nudge();
                }
                Ok(Removed {
                    lines: done.lines,
                    left: done.left,
                    app: done.app,
                })
            }
            Err(why) => Err(Refusal::bad_input(why.to_string())),
        }
    }
}

#[cfg(test)]
#[path = "tests/installpress.rs"]
mod tests;
