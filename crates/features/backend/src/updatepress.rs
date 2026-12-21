use std::sync::Arc;

use prw_answers::refusal::{Refusal, RefusalKind};
use prw_answers::updateline::{InstallDone, UpdateApplyAnswer, UpdateCheckAnswer, UpdateLine};
use prw_types::statedir::StateDir;
use tokio_util::sync::CancellationToken;

use crate::parts::BackendParts;
use crate::runtime::AppRuntime;

const TURN: f64 = 60.0;

pub struct UpdatePress;

impl UpdatePress {
    pub(crate) fn turn_duration() -> std::time::Duration {
        prw_types::clock::real(TURN)
    }

    pub fn check_typed(
        runtime: &AppRuntime,
    ) -> Result<UpdateCheckAnswer, (RefusalKind, UpdateCheckAnswer)> {
        let typed = prw_updates::Updates::of(
            &runtime.state_dir,
            runtime.parts.git(),
            runtime.parts.feed(),
            runtime.parts.programs(),
            runtime.parts.notifier(),
        )
        .look_now_typed();
        if typed.ok {
            runtime.nudge();
            Ok(typed)
        } else {
            Err((RefusalKind::Failed, typed))
        }
    }

    pub fn line_typed(
        state_dir: &StateDir,
        parts: &dyn BackendParts,
        runtime: Option<&AppRuntime>,
    ) -> Result<UpdateLine, Refusal> {
        if let Some(line) = runtime.and_then(|rt| rt.slices.load().update_line.clone()) {
            return Ok(line);
        }
        Ok(prw_updates::Line(
            &prw_updates::Updates::of(
                state_dir,
                parts.git(),
                parts.feed(),
                parts.programs(),
                parts.notifier(),
            )
            .status(),
        )
        .answer_typed())
    }

    fn finish_apply(
        runtime: &AppRuntime,
        mut typed: UpdateApplyAnswer,
        check_swapped: bool,
    ) -> Result<UpdateApplyAnswer, (RefusalKind, UpdateApplyAnswer)> {
        let swapped = check_swapped && prw_updates::Updates::swapped_app();
        typed.restarting = typed.updated && (typed.installed_app.is_some() || swapped);
        if typed.ok {
            runtime.nudge();
            Ok(typed)
        } else {
            Err((RefusalKind::Conflict, typed))
        }
    }

    fn apply_done(
        outcome: Result<UpdateApplyAnswer, (RefusalKind, UpdateApplyAnswer)>,
    ) -> Result<InstallDone, Refusal> {
        match outcome {
            Ok(done) => Ok(InstallDone {
                message: done.message,
                installed_app: done.installed_app.map(std::path::PathBuf::from),
            }),
            Err((_, done)) => Err(Refusal::conflict(done.message)),
        }
    }

    pub fn apply_typed(
        runtime: &AppRuntime,
        edition: Option<&str>,
    ) -> Result<UpdateApplyAnswer, (RefusalKind, UpdateApplyAnswer)> {
        let edition = edition.and_then(prw_updates::Edition::parse);
        let typed = prw_updates::Updates::of(
            &runtime.state_dir,
            runtime.parts.git(),
            runtime.parts.feed(),
            runtime.parts.programs(),
            runtime.parts.notifier(),
        )
        .apply_for_typed(prw_updates::How::Update, edition);
        Self::finish_apply(runtime, typed, true)
    }

    pub fn apply_install_typed(
        runtime: &AppRuntime,
        edition: Option<&str>,
    ) -> Result<InstallDone, Refusal> {
        Self::apply_done(Self::apply_typed(runtime, edition))
    }

    pub fn install_plus_typed(
        runtime: &AppRuntime,
    ) -> Result<UpdateApplyAnswer, (RefusalKind, UpdateApplyAnswer)> {
        let typed = prw_updates::Updates::of(
            &runtime.state_dir,
            runtime.parts.git(),
            runtime.parts.feed(),
            runtime.parts.programs(),
            runtime.parts.notifier(),
        )
        .install_plus_typed(prw_updates::How::Update);
        Self::finish_apply(runtime, typed, false)
    }

    pub fn install_plus_done_typed(runtime: &AppRuntime) -> Result<InstallDone, Refusal> {
        Self::apply_done(Self::install_plus_typed(runtime))
    }

    pub fn whatsnew_typed(
        parts: &dyn BackendParts,
        ask: &prw_answers::whatsnew::WhatsNewAsk,
    ) -> prw_answers::whatsnew::WhatsNew {
        prw_updates::Updates::whats_new_typed(ask, parts.git())
    }

    pub async fn follow(runtime: Arc<AppRuntime>, stop: CancellationToken) {
        loop {
            let (dir, parts) = (runtime.state_dir.clone(), Arc::clone(&runtime.parts));
            let tick = tokio::task::spawn_blocking(move || {
                prw_updates::Updates::of(
                    &dir,
                    parts.git(),
                    parts.feed(),
                    parts.programs(),
                    parts.notifier(),
                )
                .tick()
            });
            tokio::select! {
                () = stop.cancelled() => return,
                _ = tick => {}
            }
            tokio::select! {
                () = stop.cancelled() => return,
                () = tokio::time::sleep(Self::turn_duration()) => {}
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/updatepress.rs"]
mod tests;
