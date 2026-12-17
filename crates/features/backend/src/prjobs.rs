use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;

use prw_core::log;
use prw_core::process;
use prw_store::prjob::{Enqueued, JobSpawning, PrWork};
use prw_types::failure::Failure;
use tokio_util::sync::CancellationToken;

use crate::inflight::{Holder, InFlight};

pub trait JobWork: Send + Sync {
    fn run(&self, key: &str, work: PrWork) -> Result<(), Failure>;
}

#[derive(Clone)]
pub struct PrJobs {
    flights: InFlight,
    work: Arc<dyn JobWork>,
    closing: CancellationToken,
    ended: Arc<dyn Fn() + Send + Sync>,
}

impl PrJobs {
    pub fn new(
        flights: InFlight,
        work: Arc<dyn JobWork>,
        closing: CancellationToken,
        ended: Arc<dyn Fn() + Send + Sync>,
    ) -> PrJobs {
        PrJobs {
            flights,
            work,
            closing,
            ended,
        }
    }

    pub fn left_after(&self, limit: Duration) -> usize {
        self.flights.jobs_left_after(limit)
    }

    fn enqueue(&self, key: &str, work: PrWork) -> Enqueued {
        if self.closing.is_cancelled() {
            return Enqueued::Closing;
        }
        let Some(flight) = self.flights.enter_as(key, Holder::Job) else {
            return Enqueued::AlreadyRunning;
        };
        let (jobs, at) = (self.clone(), key.to_string());
        let dispatch = tracing::dispatcher::get_default(Clone::clone);
        let spawned = std::thread::Builder::new()
            .name("prw-pr-job".into())
            .spawn(move || {
                let _ended = Ended(Arc::clone(&jobs.ended));
                let _flight = flight;
                tracing::dispatcher::with_default(&dispatch, || jobs.run(&at, work));
            });
        match spawned {
            Ok(_) => Enqueued::Started,
            Err(why) => {
                log::action(&format!("{key}: the {} did not start: {why}", work.word()));
                Enqueued::Closing
            }
        }
    }

    fn run(&self, key: &str, work: PrWork) {
        if let Err(why) = process::beside_the_check(|| self.work.run(key, work)) {
            log::action(&format!("{key}: {}: {}", work.word(), why.line));
        }
    }
}

struct Ended(Arc<dyn Fn() + Send + Sync>);

impl Drop for Ended {
    fn drop(&mut self) {
        (self.0)();
    }
}

impl JobSpawning for PrJobs {
    fn running(&self) -> HashSet<String> {
        self.flights.keys()
    }

    fn is_running(&self, key: &str) -> bool {
        self.flights.is_active(key)
    }

    fn spawn(&self, key: &str, work: PrWork) -> Option<Enqueued> {
        Some(self.enqueue(key, work))
    }
}

pub struct PressJobs(pub PrJobs);

impl JobSpawning for PressJobs {
    fn running(&self) -> HashSet<String> {
        self.0.flights.job_keys()
    }

    fn is_running(&self, key: &str) -> bool {
        self.0.flights.holder(key) == Some(Holder::Job)
    }

    fn spawn(&self, key: &str, work: PrWork) -> Option<Enqueued> {
        if self.0.flights.holder(key) == Some(Holder::Press) {
            return None;
        }
        Some(self.0.enqueue(key, work))
    }
}

#[cfg(test)]
#[path = "tests/prjobs.rs"]
mod tests;
