//! The wait for a running check: an update swaps the code only between two checks.
use std::thread::sleep;
use std::time::{Duration, Instant};

use prw_core::clock;
use prw_core::power::Power;
use prw_core::statedir::StateDir;

/// An update swaps the code only between two checks: it waits this long for a running check.
const SWAP_WAIT: Duration = Duration::from_secs(300);

/// The state folder's checks, as an update waits for them.
pub(crate) struct Between<'a> {
    pub state_dir: &'a StateDir,
}

impl Between<'_> {
    /// True once no check runs (at most `SWAP_WAIT` of waiting): the swap never happens under a running check.
    #[allow(clippy::disallowed_methods)] // stray until app-root
    pub fn wait(&self) -> bool {
        let began = Instant::now();
        let power = Power::of(self.state_dir);
        while power.checking(clock::now()) {
            if began.elapsed() >= SWAP_WAIT {
                return false;
            }
            sleep(Duration::from_secs(1));
        }
        true
    }
}
