use std::thread::sleep;
use std::time::{Duration, Instant};

use prw_core::clock;
use prw_core::power::Power;
use prw_core::statedir::StateDir;

const SWAP_WAIT: Duration = Duration::from_secs(300);

pub(crate) struct Between<'a> {
    pub state_dir: &'a StateDir,
}

impl Between<'_> {
    #[allow(clippy::disallowed_methods)]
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
