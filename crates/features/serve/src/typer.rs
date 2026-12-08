use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

type Job = Box<dyn FnOnce() + Send>;

pub struct Typer {
    jobs: Mutex<Option<Sender<Job>>>,
    ended: Mutex<Receiver<()>>,
    left: Arc<AtomicUsize>,
}

impl Typer {
    pub fn start() -> Self {
        let (jobs, waiting) = channel::<Job>();
        let (running, ended) = channel::<()>();
        let left = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&left);
        std::thread::spawn(move || {
            let _running = running;
            for job in waiting {
                let _ = catch_unwind(AssertUnwindSafe(job));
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
        let jobs = self.jobs.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(jobs) = jobs.as_ref() {
            self.left.fetch_add(1, Ordering::SeqCst);
            let _ = jobs.send(Box::new(job));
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
