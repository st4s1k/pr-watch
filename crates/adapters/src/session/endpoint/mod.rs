use prw_types::statedir::StateDir;
use std::path::PathBuf;

use tokio::io::{AsyncRead, AsyncWrite};

#[cfg(unix)]
mod unix;
#[cfg(unix)]
pub use unix::{Connector, Listener};

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::{Connector, Listener};

pub trait Duplex: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> Duplex for T {}

pub trait Accept {
    async fn accept(&mut self) -> std::io::Result<Box<dyn Duplex>>;
}

const SUFFIX: &str = ".sock";
const META_SUFFIX: &str = ".meta.json";

pub const SOCKET_PATH_MAX: usize = 100;
const PIPE_PREFIX: &str = r"\\.\pipe\pr-watch-";
const PIPE_NAME_MAX: usize = 256;
const HASH_DIGITS: usize = 16;

fn fnv1a(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325u64, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

pub struct Endpoint<'a> {
    state: &'a StateDir,
}

impl<'a> Endpoint<'a> {
    pub fn new(state: &'a StateDir) -> Self {
        Self { state }
    }

    pub fn folder(&self) -> PathBuf {
        self.state.join("sessions")
    }

    pub fn unaddressable(&self, id: &str) -> Option<PathBuf> {
        let path = self.marker(id);
        (cfg!(unix) && path.as_os_str().len() > SOCKET_PATH_MAX).then_some(path)
    }

    fn marker(&self, id: &str) -> PathBuf {
        let folder = self.folder();
        let whole = folder.join(format!("{id}{SUFFIX}"));
        if !cfg!(unix) || whole.as_os_str().len() <= SOCKET_PATH_MAX {
            return whole;
        }
        let hash = fnv1a(id);
        let room = SOCKET_PATH_MAX.saturating_sub(folder.as_os_str().len() + 1 + SUFFIX.len() + 9);
        let start: String = id.chars().take(room).collect();
        folder.join(format!("{start}-{:08x}{SUFFIX}", hash & 0xffff_ffff))
    }

    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn pipe_name(&self, id: &str) -> String {
        let hash = fnv1a(&format!("{}\0{id}", self.state.display()));
        let room = PIPE_NAME_MAX - PIPE_PREFIX.len() - 1 - HASH_DIGITS;
        let start: String = id
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .take(room)
            .collect();
        format!("{PIPE_PREFIX}{start}-{hash:0HASH_DIGITS$x}")
    }

    pub fn ids(&self) -> Vec<String> {
        let mut ids: Vec<String> = std::fs::read_dir(self.folder())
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

    pub fn meta(&self, id: &str) -> PathBuf {
        self.folder().join(format!("{id}{META_SUFFIX}"))
    }

    pub fn forget(&self, id: &str) {
        Self::remove_if_present(&self.marker(id));
        Self::remove_if_present(&self.meta(id));
    }

    pub(crate) fn remove_if_present(path: &std::path::Path) {
        if let Err(why) = std::fs::remove_file(path) {
            if why.kind() != std::io::ErrorKind::NotFound {
                tracing::warn!(path = %path.display(), %why, "could not remove session file");
            }
        }
    }
}

#[cfg(test)]
#[path = "../tests/endpoint.rs"]
mod tests;
