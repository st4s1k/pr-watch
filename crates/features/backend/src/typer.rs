use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, RecvTimeoutError, SyncSender};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use prw_core::process;

type Job = Box<dyn FnOnce() + Send>;

pub struct Typer {
    jobs: Mutex<Option<SyncSender<Job>>>,
    ended: Mutex<Receiver<()>>,
    left: Arc<AtomicUsize>,
}

impl Typer {
    pub fn start() -> Self {
        Self::start_with_capacity(1024)
    }

    pub(crate) fn start_with_capacity(capacity: usize) -> Self {
        let (jobs, waiting) = sync_channel::<Job>(capacity);
        let (running, ended) = sync_channel::<()>(1);
        let left = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&left);
        std::thread::spawn(move || {
            let _running = running;
            for job in waiting {
                if catch_unwind(AssertUnwindSafe(|| process::beside_the_check(job))).is_err() {
                    tracing::debug!("typer: a background job panicked; the worker goes on");
                }
                counted.fetch_sub(1, Ordering::SeqCst);
            }
        });
        Self {
            jobs: Mutex::new(Some(jobs)),
            ended: Mutex::new(ended),
            left,
        }
    }

    pub fn push(&self, job: impl FnOnce() + Send + 'static) {
        let jobs = self
            .jobs
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        if let Some(jobs) = jobs {
            self.left.fetch_add(1, Ordering::SeqCst);
            if jobs.send(Box::new(job)).is_err() {
                self.left.fetch_sub(1, Ordering::SeqCst);
            }
        }
    }

    pub fn left(&self) -> usize {
        self.left.load(Ordering::SeqCst)
    }

    pub fn finish(&self, within: Duration) -> bool {
        self.jobs
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        let ended = self.ended.lock().unwrap_or_else(PoisonError::into_inner);
        ended.recv_timeout(within) != Err(RecvTimeoutError::Timeout)
    }
}

#[cfg(test)]
#[path = "tests/typer.rs"]
mod tests;
