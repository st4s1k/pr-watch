use prw_types::statedir::StateDir;
use std::fs::{DirBuilder, Permissions};
use std::io;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::os::unix::net::UnixStream as Stream;
use std::path::PathBuf;

use super::{Accept, Duplex, Endpoint};

pub struct Connector<'a> {
    endpoint: Endpoint<'a>,
}

impl<'a> Connector<'a> {
    pub fn new(state: &'a StateDir) -> Self {
        Self {
            endpoint: Endpoint::new(state),
        }
    }

    pub fn connect(&self, id: &str) -> io::Result<Stream> {
        Stream::connect(self.endpoint.marker(id))
    }

    pub async fn connect_async(&self, id: &str) -> io::Result<Box<dyn Duplex>> {
        Ok(Box::new(
            tokio::net::UnixStream::connect(self.endpoint.marker(id)).await?,
        ))
    }
}

pub struct Listener {
    socket: tokio::net::UnixListener,
    path: PathBuf,
}

impl Listener {
    pub fn bind(state_dir: &StateDir, id: &str) -> io::Result<Listener> {
        let endpoint = Endpoint::new(state_dir);
        let folder = endpoint.folder();
        DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&folder)?;
        std::fs::set_permissions(&folder, Permissions::from_mode(0o700))?;
        let path = endpoint.marker(id);
        if path.exists() && Connector::new(state_dir).connect(id).is_ok() {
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

impl Accept for Listener {
    async fn accept(&mut self) -> io::Result<Box<dyn Duplex>> {
        Listener::accept(self).await
    }
}
