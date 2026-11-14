//! The serve that ends after an update swapped the app is replaced: the new app's `prw serve` starts, detached, with
//! `--restarted` (it waits for this one's lock, then keeps the same port and token from the db).
use prw_core::statedir::StateDir;
use std::process::{Command, Stdio};

use crate::error::Restart;

/// The next `prw serve` of one settings folder.
pub struct NextServe<'a>(&'a StateDir);

impl<'a> NextServe<'a> {
    pub fn of(state_dir: &'a StateDir) -> Self {
        Self(state_dir)
    }

    /// Starts it from this program's path, which the swap made the new app's.
    #[allow(clippy::disallowed_methods)] // stray: no owner item yet
    pub fn start(&self) -> Result<(), Restart> {
        let program = std::env::current_exe().map_err(Restart::NoOwnPlace)?;
        let mut command = Command::new(program);
        command
            .arg("serve")
            .arg("--state-dir")
            .arg(self.0)
            .arg("--restarted")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut command, 0);
        command.spawn().map(|_| ()).map_err(Restart::NotStarted)
    }
}
