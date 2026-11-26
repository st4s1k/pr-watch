use std::fs::{File, OpenOptions, TryLockError};
use std::io::Write;
use std::time::{Duration, Instant};

use prw_core::statedir::StateDir;
use prw_core::wire::{usage, Failure};

pub struct Once<'a>(&'a StateDir);

const SAID: &str = "PR Watch is already running.\n";
const WAIT: Duration = Duration::from_secs(10);
const RESTART_WAIT: Duration = Duration::from_secs(30);

impl<'a> Once<'a> {
    pub fn of(state_dir: &'a StateDir) -> Self {
        Self(state_dir)
    }

    #[allow(clippy::disallowed_methods)]
    pub fn take(&self, restarted: bool) -> Result<Result<File, &'static str>, Failure> {
        std::fs::create_dir_all(self.0).map_err(|why| usage(why.to_string()))?;
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(self.0.serve_lock())
            .map_err(|why| usage(format!("serve: no lock file: {why}")))?;
        let ends = Instant::now() + if restarted { RESTART_WAIT } else { WAIT };
        loop {
            match file.try_lock() {
                Ok(()) => return Ok(Ok(file)),
                Err(TryLockError::WouldBlock) => {}
                Err(TryLockError::Error(why)) => return Err(usage(format!("serve: lock: {why}"))),
            }
            if let Some(page) = crate::quit::Serve::of(self.0)
                .url("/")
                .ok()
                .filter(|_| !restarted)
            {
                let mut out = std::io::stdout();
                let _ = writeln!(out, "{page}").and_then(|()| out.flush());
                return Ok(Err(SAID));
            }
            if Instant::now() >= ends {
                return Err(usage(
                    "another prw serve holds this settings folder and does not answer",
                ));
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}
