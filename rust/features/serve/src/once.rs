//! One `prw serve` per settings folder: a lock file the running one holds until it ends (the system drops it with the
//! process, so a lock left by a dead one never blocks). A second start opens the running one's page instead.
use std::fs::{File, OpenOptions, TryLockError};
use std::path::Path;
use std::time::{Duration, Instant};

use prw_core::wire::{usage, Failure};
use prw_core::{open, paths};

const SAID: &str = "PR Watch is already running: opened it.\n";
const WAIT: Duration = Duration::from_secs(10);

/// The lock, or `None` when another prw serve of this folder runs and its page is open now. A holder that does not
/// answer (it is ending, as in a restart) is waited for up to 10 s.
pub fn take(state_dir: &Path) -> Result<Result<File, &'static str>, Failure> {
    std::fs::create_dir_all(state_dir).map_err(|why| usage(why.to_string()))?;
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(paths::serve_lock(state_dir))
        .map_err(|why| usage(format!("serve: no lock file: {why}")))?;
    let ends = Instant::now() + WAIT;
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(Ok(file)),
            Err(TryLockError::WouldBlock) => {}
            Err(TryLockError::Error(why)) => return Err(usage(format!("serve: lock: {why}"))),
        }
        if let Ok(page) = crate::quit::url(state_dir, "/") {
            open::path(Path::new(&page)).map_err(usage)?;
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
