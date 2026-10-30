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

/// A Unix socket's path holds 104 bytes on macOS (108 on Linux); a longer one is cut.
const SOCKET_PATH_MAX: usize = 100;

/// The session's file: `<id>.sock`. Where a Unix socket's path would be too long, the id's start and a hash of the
/// whole id (a name still tells which session it is, and no two ids share one).
fn marker(state_dir: &Path, id: &str) -> PathBuf {
    let folder = folder(state_dir);
    let whole = folder.join(format!("{id}{SUFFIX}"));
    if !cfg!(unix) || whole.as_os_str().len() <= SOCKET_PATH_MAX {
        return whole;
    }
    let hash = id.bytes().fold(0xcbf2_9ce4_8422_2325u64, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    });
    let room = SOCKET_PATH_MAX.saturating_sub(folder.as_os_str().len() + 1 + SUFFIX.len() + 9);
    let start: String = id.chars().take(room).collect();
    folder.join(format!("{start}-{:08x}{SUFFIX}", hash & 0xffff_ffff))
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
