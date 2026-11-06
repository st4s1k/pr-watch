//! A Unix socket in a folder only you can open.
use std::fs::{DirBuilder, Permissions};
use std::io;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::os::unix::net::UnixStream as Stream;
use std::path::{Path, PathBuf};

use super::{folder, marker, Duplex};

pub fn connect(state_dir: &Path, id: &str) -> io::Result<Stream> {
    Stream::connect(marker(state_dir, id))
}

pub async fn connect_async(state_dir: &Path, id: &str) -> io::Result<Box<dyn Duplex>> {
    Ok(Box::new(
        tokio::net::UnixStream::connect(marker(state_dir, id)).await?,
    ))
}

pub struct Listener {
    socket: tokio::net::UnixListener,
    path: PathBuf,
}

impl Listener {
    /// Binds the session's socket; a live host with that id makes it fail, a dead one's socket is replaced. The socket
    /// is bound under another name and renamed into place already listening: a `<id>.sock` that refuses is always a
    /// dead host's, so a list that forgets it never takes a starting host's socket away.
    pub fn bind(state_dir: &Path, id: &str) -> io::Result<Listener> {
        let folder = folder(state_dir);
        DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&folder)?;
        std::fs::set_permissions(&folder, Permissions::from_mode(0o700))?;
        let path = marker(state_dir, id);
        if path.exists() && connect(state_dir, id).is_ok() {
            return Err(io::Error::new(
                io::ErrorKind::AddrInUse,
                format!("session {id} is running"),
            ));
        }
        let fresh = path.with_extension("new");
        let _ = std::fs::remove_file(&fresh);
        let socket = tokio::net::UnixListener::bind(&fresh)?;
        std::fs::set_permissions(&fresh, Permissions::from_mode(0o600))?;
        std::fs::rename(&fresh, &path)?;
        Ok(Listener { socket, path })
    }

    pub async fn accept(&mut self) -> io::Result<Box<dyn Duplex>> {
        Ok(Box::new(self.socket.accept().await?.0))
    }

    pub fn close(&self) {
        let _ = std::fs::remove_file(&self.path);
    }
}
