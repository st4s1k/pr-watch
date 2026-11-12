//! The serve that ends after an update swapped the app is replaced: the new app's `prw serve` starts, detached, with
//! `--restarted` (it waits for this one's lock, then keeps the same port and token from the db).
use prw_core::statedir::StateDir;
use std::process::{Command, Stdio};

/// Starts the next `prw serve` from this program's path, which the swap made the new app's.
#[allow(clippy::disallowed_methods)] // stray: no owner item yet
pub fn start_next(state_dir: &StateDir) -> Result<(), String> {
    let program = std::env::current_exe().map_err(|why| why.to_string())?;
    let mut command = Command::new(program);
    command
        .arg("serve")
        .arg("--state-dir")
        .arg(state_dir)
        .arg("--restarted")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    command.spawn().map(|_| ()).map_err(|why| why.to_string())
}
