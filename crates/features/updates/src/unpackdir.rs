use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use prw_types::clock;

#[cfg(unix)]
use std::os::unix::fs::DirBuilderExt;

static COUNTER: AtomicU32 = AtomicU32::new(0);
const ATTEMPTS: u32 = 100;

pub(crate) struct UnpackDir;

impl UnpackDir {
    pub(crate) fn create(app: &Path) -> io::Result<PathBuf> {
        for _ in 0..ATTEMPTS {
            let tail = format!(
                "unpack-{}-{}-{}",
                std::process::id(),
                clock::now(),
                COUNTER.fetch_add(1, Ordering::Relaxed)
            );
            let path = prw_core::here::beside(app, &tail);
            match Self::make(&path) {
                Ok(()) => return Ok(path),
                Err(why) if why.kind() == io::ErrorKind::AlreadyExists => {}
                Err(why) => return Err(why),
            }
        }
        Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "no free folder name to unpack into",
        ))
    }

    fn make(path: &Path) -> io::Result<()> {
        #[cfg(unix)]
        {
            fs::DirBuilder::new().mode(0o700).create(path)
        }
        #[cfg(not(unix))]
        {
            fs::DirBuilder::new().create(path)
        }
    }
}

#[cfg(test)]
#[path = "tests/unpackdir.rs"]
mod tests;
