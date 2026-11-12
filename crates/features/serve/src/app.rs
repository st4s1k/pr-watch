//! What the routes share: the token, the folders, the db, the stream's channel and the phone's listener. Each listener
//! has its own `App`: the computer's own address, and the phone's.
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::table::Registry;
use prw_loop::Watcher;
use prw_pages::Templates;
use tokio::sync::{broadcast, watch};

use crate::phone::Phone;
use crate::terminal::Terminals;

pub struct Shared {
    pub token: String,
    pub state_dir: StateDir,
    pub pages: PathBuf,
    /// The htmx pages' templates, and their live reload while a folder is read.
    pub templates: Arc<Templates>,
    /// The one connection that writes; readers open their own.
    pub db: Mutex<Connection>,
    pub hub: broadcast::Sender<String>,
    pub phone: Phone,
    /// The page's terminals that are open.
    pub terminals: Terminals,
    pub registry: Arc<Registry>,
    /// The check loop: Check now, the power, the status.
    pub watcher: Arc<Watcher>,
    /// Quit: prw serve ends.
    pub quit: watch::Sender<bool>,
}

#[derive(Clone)]
pub struct App {
    pub shared: Arc<Shared>,
    /// A request on the phone's listener.
    pub lan: bool,
    /// This listener ends (Quit, or phone access off).
    pub stop: watch::Receiver<bool>,
}

impl Shared {
    /// A connection of its own for a read: the writing one is not held while the cards are put together.
    pub fn reader(&self) -> Result<Connection, String> {
        prw_core::store::open(&self.state_dir.db())
    }

    pub fn with_db<T>(&self, work: impl FnOnce(&mut Connection) -> T) -> T {
        work(
            &mut self
                .db
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()),
        )
    }
}
