//! One `prw serve` per settings folder: a lock file the running one holds until it ends (the system drops it with the
//! process, so a lock left by a dead one never blocks). A second start prints the running one's address, as a first
//! start does, so the app that started it takes that one; from a terminal it also opens the page.
use std::fs::{File, OpenOptions, TryLockError};
use std::io::{IsTerminal, Write};
use std::path::Path;
use std::time::{Duration, Instant};

use prw_core::open;
use prw_core::statedir::StateDir;
use prw_core::wire::{usage, Failure};

/// The serve lock of one settings folder.
pub struct Once<'a>(&'a StateDir);

const SAID: &str = "PR Watch is already running.\n";
const WAIT: Duration = Duration::from_secs(10);
const RESTART_WAIT: Duration = Duration::from_secs(30);

impl<'a> Once<'a> {
    pub fn of(state_dir: &'a StateDir) -> Self {
        Self(state_dir)
    }

    /// The lock, or the words to print when another prw serve of this folder runs: its address is printed (and, from a
    /// terminal, its page opened). A holder that does not answer (it is ending, as in a restart) is waited for up to 10 s. `restarted`: this start was made by the serve
    /// that ends after an update, so it waits for that one's lock to drop and never takes its address for a running one.
    #[allow(clippy::disallowed_methods)] // stray until app-root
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
                if out.is_terminal() {
                    open::path(Path::new(&page)).map_err(usage)?;
                }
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
