use std::thread::sleep;
use std::time::Duration;

use prw_store::power::Power;
use prw_types::clock;
use prw_types::statedir::StateDir;

const SWAP_WAIT: Duration = Duration::from_secs(300);

pub(crate) struct Between<'a> {
    pub state_dir: &'a StateDir,
}

impl Between<'_> {
    pub fn wait(&self) -> bool {
        let began = clock::begin();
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
