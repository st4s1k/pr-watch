use std::future::Future;
use std::time::Duration;

use tokio::sync::watch;
use tokio::task::JoinHandle;
use tokio::time::Instant;

pub struct Tasks {
    quit: watch::Sender<bool>,
    running: Vec<JoinHandle<()>>,
}

impl Tasks {
    pub fn new(quit: watch::Sender<bool>) -> Self {
        Self {
            quit,
            running: Vec::new(),
        }
    }

    pub fn spawn(&mut self, task: impl Future<Output = ()> + Send + 'static) {
        self.running.push(tokio::spawn(task));
    }

    pub async fn stop(self, within: Duration) {
        let _ = self.quit.send(true);
        let ends = Instant::now() + within;
        for task in self.running {
            let abort = task.abort_handle();
            if tokio::time::timeout_at(ends, task).await.is_err() {
                abort.abort();
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/tasks.rs"]
mod tests;
