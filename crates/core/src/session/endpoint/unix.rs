//! A Unix socket in a folder only you can open.
use crate::statedir::StateDir;
use std::fs::{DirBuilder, Permissions};
use std::io;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::os::unix::net::UnixStream as Stream;
use std::path::PathBuf;

use super::Duplex;

impl StateDir {
    pub fn connect_session(&self, id: &str) -> io::Result<Stream> {
        Stream::connect(self.endpoint_marker(id))
    }

    pub async fn connect_session_async(&self, id: &str) -> io::Result<Box<dyn Duplex>> {
        Ok(Box::new(
            tokio::net::UnixStream::connect(self.endpoint_marker(id)).await?,
        ))
    }
}

pub struct Listener {
    socket: tokio::net::UnixListener,
    path: PathBuf,
}

impl Listener {
    /// Binds the session's socket; a live host with that id makes it fail, a dead one's socket is replaced. The socket
    /// is bound under another name and renamed into place already listening: a `<id>.sock` that refuses is always a
    /// dead host's, so a list that forgets it never takes a starting host's socket away.
    pub fn bind(state_dir: &StateDir, id: &str) -> io::Result<Listener> {
        let folder = state_dir.endpoint_folder();
        DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&folder)?;
        std::fs::set_permissions(&folder, Permissions::from_mode(0o700))?;
        let path = state_dir.endpoint_marker(id);
        if path.exists() && state_dir.connect_session(id).is_ok() {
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
