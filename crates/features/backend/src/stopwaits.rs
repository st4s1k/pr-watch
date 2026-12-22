use std::time::Duration;

use prw_core::patience::Patience;
use prw_core::standin::StandIn;

const TASKS_SECS: u64 = 5;
const JOBS_SECS: u64 = 5;
const TYPED_SECS: u64 = 20;

const _: () = assert!(
    JOBS_SECS <= TYPED_SECS
        && prw_loop::UNWIND_SECS <= TYPED_SECS
        && TASKS_SECS + TYPED_SECS < Patience::RESTART.limit().as_secs(),
    "the new app opens beside an old one that still stops"
);

pub(crate) struct StopWaits {
    pub(crate) tasks: Duration,
    pub(crate) jobs: Duration,
    pub(crate) typed: Duration,
}

impl StopWaits {
    pub(crate) fn read() -> StopWaits {
        StopWaits {
            tasks: StandIn("PRW_STOP_TASKS_SECS").secs_or(TASKS_SECS),
            jobs: Duration::from_secs(JOBS_SECS),
            typed: Duration::from_secs(TYPED_SECS),
        }
    }
}
