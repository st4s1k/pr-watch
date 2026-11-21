//! The folder PR Watch keeps its state in. A check, a request or a command builds it once; everything else borrows it.
//! The path helpers live here; what reads or writes a file in it is a method in the module that owns the file
//! (`config`, `log`, `session`, ...). It reads as a `Path` through `Deref`, and nothing writes through it.
use std::ffi::OsStr;
use std::ops::Deref;
use std::path::{Path, PathBuf};

use crate::paths;

/// The home folder is not known and no state folder was given.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("the home folder is not known: set PRW_STATE_DIR or pass --state-dir")]
pub struct NoHome;

/// The state folder: `~/.pr-watch`, or the folder a test or `PRW_HOME` names.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(transparent)]
pub struct StateDir(PathBuf);

impl StateDir {
    pub const FOLDER: &'static str = ".pr-watch";

    pub fn new(path: impl Into<PathBuf>) -> StateDir {
        StateDir(path.into())
    }

    /// The state folder: the flag's, else `PRW_STATE_DIR`, else the home folder's `.pr-watch`.
    pub fn find(flag: Option<&str>) -> Result<StateDir, NoHome> {
        if let Some(dir) = flag {
            return Ok(StateDir::new(dir));
        }
        if let Some(dir) = std::env::var_os("PRW_STATE_DIR").filter(|dir| !dir.is_empty()) {
            return Ok(StateDir::new(dir));
        }
        dirs::home_dir()
            .map(|home| StateDir::new(home.join(Self::FOLDER)))
            .ok_or(NoHome)
    }

    pub fn config(&self) -> PathBuf {
        self.join("config.json")
    }

    /// The layout of the egui window's panes, kept at each change (`prw window`).
    pub fn window_layout(&self) -> PathBuf {
        self.join("window-layout.json")
    }

    pub fn serve_lock(&self) -> PathBuf {
        self.join("serve.lock")
    }

    pub fn rebase_lock(&self) -> PathBuf {
        self.join("rebase.lock")
    }

    pub fn db(&self) -> PathBuf {
        self.join("pr-watch.db")
    }

    /// The plugin folder of the session-only skills (`skills/<name>` links to the copies); a session gets it with
    /// `--plugin-dir`.
    pub fn session_skills(&self) -> PathBuf {
        self.join("session-skills")
    }

    pub fn checkouts(&self) -> PathBuf {
        self.join("checkouts")
    }

    /// The last screen of a session, kept as its host ends (`session::last`).
    pub fn session_screen(&self, id: &str) -> PathBuf {
        self.join("sessions").join(format!("{id}.screen"))
    }

    /// The Jira keys a ticket's session may write on, one a line: its guard reads them at every call (`prw_sessions::keys`).
    pub fn session_keys(&self, id: &str) -> PathBuf {
        self.join("sessions").join(format!("{id}.keys"))
    }

    /// A ticket's own folder (`$WORK`): its plan, notes and drafts, in PR Watch's state folder. A part of the ticket in
    /// another repo (`<KEY>@<repo>`) works in its ticket's folder.
    pub fn ticket_work(&self, key: &str) -> PathBuf {
        self.join("tickets")
            .join(paths::ticket_of(key).replace(['/', '\\'], "_"))
    }

    /// The folder a chat's session works in.
    pub fn chat_folder(&self, id: &str) -> PathBuf {
        self.join("chats").join(id)
    }

    pub fn logs(&self) -> PathBuf {
        self.join("logs")
    }

    pub fn log(&self, name: &str) -> PathBuf {
        self.logs().join(format!("{name}.log"))
    }

    pub fn archive(&self) -> PathBuf {
        self.logs().join("archive")
    }
}

impl Deref for StateDir {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.0
    }
}

impl AsRef<Path> for StateDir {
    fn as_ref(&self) -> &Path {
        &self.0
    }
}

impl AsRef<OsStr> for StateDir {
    fn as_ref(&self) -> &OsStr {
        self.0.as_os_str()
    }
}

impl From<PathBuf> for StateDir {
    fn from(path: PathBuf) -> StateDir {
        StateDir(path)
    }
}

impl From<&Path> for StateDir {
    fn from(path: &Path) -> StateDir {
        StateDir(path.to_path_buf())
    }
}
