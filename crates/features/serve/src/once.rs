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

const SAID: &str = "PR Watch is already running.\n";
const WAIT: Duration = Duration::from_secs(10);
const RESTART_WAIT: Duration = Duration::from_secs(30);

/// The lock, or `None` when another prw serve of this folder runs: its address is printed (and, from a terminal, its
/// page opened). A holder that does not
/// answer (it is ending, as in a restart) is waited for up to 10 s. `restarted`: this start was made by the serve
/// that ends after an update, so it waits for that one's lock to drop and never takes its address for a running one.
#[allow(clippy::disallowed_methods)] // stray until app-root
pub fn take(state_dir: &StateDir, restarted: bool) -> Result<Result<File, &'static str>, Failure> {
    std::fs::create_dir_all(state_dir).map_err(|why| usage(why.to_string()))?;
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(state_dir.serve_lock())
        .map_err(|why| usage(format!("serve: no lock file: {why}")))?;
    let ends = Instant::now() + if restarted { RESTART_WAIT } else { WAIT };
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(Ok(file)),
            Err(TryLockError::WouldBlock) => {}
            Err(TryLockError::Error(why)) => return Err(usage(format!("serve: lock: {why}"))),
        }
        if let Some(page) = crate::quit::url(state_dir, "/").ok().filter(|_| !restarted) {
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
