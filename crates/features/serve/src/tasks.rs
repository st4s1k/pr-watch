use std::future::Future;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use prw_core::log;
use prw_types::statedir::StateDir;
use tokio::task::{JoinError, JoinSet};
use tokio::time::Instant;
use tokio_util::sync::CancellationToken;

pub struct Tasks {
    cancel: CancellationToken,
    set: JoinSet<String>,
    state_dir: Option<StateDir>,
    card_errors: Arc<Mutex<Vec<String>>>,
}

impl Tasks {
    pub fn new(cancel: CancellationToken) -> Self {
        Self {
            cancel,
            set: JoinSet::new(),
            state_dir: None,
            card_errors: Arc::new(Mutex::new(Vec::new())),
        }
    }

    #[must_use]
    pub fn with_state_dir(mut self, state_dir: StateDir) -> Self {
        self.state_dir = Some(state_dir);
        self
    }

    pub fn cancel(&self) -> CancellationToken {
        self.cancel.clone()
    }

    pub fn card_errors(&self) -> Vec<String> {
        self.card_errors
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    pub fn spawn(&mut self, name: &'static str, task: impl Future<Output = ()> + Send + 'static) {
        self.set.spawn(async move {
            task.await;
            name.to_string()
        });
    }

    pub fn poll_finished(&mut self) {
        while let Some(outcome) = self.set.try_join_next() {
            self.record_outcome(outcome);
        }
    }

    fn record_outcome(&self, outcome: Result<String, JoinError>) {
        let Err(err) = outcome else {
            return;
        };
        if !err.is_panic() {
            return;
        }
        let detail = Self::panic_detail(err);
        let said = format!("task panicked: {detail}");
        log::action(&said);
        if let Some(dir) = &self.state_dir {
            let _ = prw_errors::Report::new("task", "error", &said).send(dir);
        }
        self.card_errors
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(said);
    }

    fn panic_detail(err: JoinError) -> String {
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
        while let Ok(Some(outcome)) = tokio::time::timeout_at(ends, self.set.join_next()).await {
            self.record_outcome(outcome);
        }
        if !self.set.is_empty() {
            self.set.abort_all();
            while let Some(outcome) = self.set.join_next().await {
                self.record_outcome(outcome);
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/tasks.rs"]
mod tests;
