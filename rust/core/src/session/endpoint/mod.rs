//! A session's socket per system, with the same few words: `connect` (one-shot, blocking), `connect_async` (for the
//! attach), and a `Listener` for the host. The ids of the sessions are the `<id>.sock` files in the sessions folder:
//! the socket itself on Unix, a marker beside the named pipe on Windows.
use std::path::{Path, PathBuf};

use tokio::io::{AsyncRead, AsyncWrite};

#[cfg(unix)]
mod unix;
#[cfg(unix)]
pub use unix::{connect, connect_async, Listener};

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::{connect, connect_async, Listener};

/// Both halves of a connection, whatever carries them.
pub trait Duplex: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> Duplex for T {}

const SUFFIX: &str = ".sock";

/// The folder of the sessions' sockets; only you can open it.
pub fn folder(state_dir: &Path) -> PathBuf {
    state_dir.join("sessions")
}

fn marker(state_dir: &Path, id: &str) -> PathBuf {
    folder(state_dir).join(format!("{id}{SUFFIX}"))
}

/// Every session id the folder knows, live or left behind.
pub fn ids(state_dir: &Path) -> Vec<String> {
    let mut ids: Vec<String> = std::fs::read_dir(folder(state_dir))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            name.strip_suffix(SUFFIX).map(str::to_string)
        })
        .collect();
    ids.sort();
    ids
}

/// Forget a session whose host is gone.
pub fn forget(state_dir: &Path, id: &str) {
    let _ = std::fs::remove_file(marker(state_dir, id));
}
