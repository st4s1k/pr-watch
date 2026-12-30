use std::future::Future;
use std::time::Duration;

use prw_core::log;
use prw_types::statedir::StateDir;
use tokio::task::{JoinError, JoinSet};
use tokio::time::Instant;
use tokio_util::sync::CancellationToken;
use tokio_util::task::AbortOnDropHandle;

pub struct Tasks {
    cancel: CancellationToken,
    set: JoinSet<()>,
    state_dir: Option<StateDir>,
}

impl Tasks {
    pub fn new(cancel: CancellationToken) -> Self {
        Self {
            cancel,
            set: JoinSet::new(),
            state_dir: None,
        }
    }

    #[must_use]
    pub fn with_state_dir(mut self, state_dir: StateDir) -> Self {
        self.state_dir = Some(state_dir);
        self
    }

    pub fn spawn(&mut self, name: &'static str, task: impl Future<Output = ()> + Send + 'static) {
        while self.set.try_join_next().is_some() {}
        let state_dir = self.state_dir.clone();
        self.set.spawn(async move {
            if let Err(ended) = AbortOnDropHandle::new(tokio::spawn(task)).await {
                Self::panicked(name, ended, state_dir.as_ref());
            }
        });
    }

    fn panicked(name: &str, ended: JoinError, state_dir: Option<&StateDir>) {
        if !ended.is_panic() {
            return;
        }
        let said = format!("{name} task panicked: {}", Self::panic_detail(ended));
        log::action(&said);
        if let Some(dir) = state_dir {
            if prw_errors::Report::new("task", "error", &said)
                .send(dir)
                .is_none()
            {
                tracing::debug!("could not send task panic report");
            }
        }
    }

    pub(crate) fn panic_detail(err: JoinError) -> String {
        let payload = err.into_panic();
        if let Some(s) = payload.downcast_ref::<&str>() {
            (*s).to_string()
        } else if let Some(s) = payload.downcast_ref::<String>() {
            s.clone()
        } else {
            "unknown panic".to_string()
        }
    }

    pub async fn stop(&mut self, within: Duration) {
        self.cancel.cancel();
        let ends = Instant::now() + within;
        while let Ok(Some(_)) = tokio::time::timeout_at(ends, self.set.join_next()).await {}
        if !self.set.is_empty() {
            self.set.abort_all();
            while self.set.join_next().await.is_some() {}
        }
    }
}

#[cfg(test)]
#[path = "tests/tasks.rs"]
mod tests;
