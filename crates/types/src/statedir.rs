use std::ffi::{OsStr, OsString};
use std::ops::Deref;
use std::path::{Path, PathBuf};

use crate::prkey::{PrKey, PrNumber};
use crate::reponame::RepoName;
use crate::sessionid::SessionId;
use crate::ticketkey::TicketKey;

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum StateDirError {
    #[error("--state-dir needs a folder")]
    FlagWithoutFolder,
    #[error("the home folder is not known: set PRW_STATE_DIR or pass --state-dir")]
    NoHome,
    #[error("PR_WATCH_CONFIG must name a config.json file by its full path: {}", .0.display())]
    NotAConfigFile(PathBuf),
    #[error("the current folder is not known: name the state folder by its full path: {}", .0.display())]
    NoCurrentFolder(PathBuf),
}

#[derive(Default)]
struct Named<'a> {
    flag: Option<&'a str>,
    state_dir: Option<OsString>,
    config: Option<OsString>,
    home: Option<PathBuf>,
    current: Option<PathBuf>,
}

impl<'a> Named<'a> {
    fn in_this_process(flag: Option<&'a str>) -> Self {
        Named {
            flag,
            state_dir: std::env::var_os(StateDir::VARIABLE),
            config: std::env::var_os("PR_WATCH_CONFIG"),
            home: dirs::home_dir(),
            current: std::env::current_dir().ok(),
        }
    }

    fn state_dir(self) -> Result<StateDir, StateDirError> {
        if let Some(dir) = self.flag {
            return Self::full(PathBuf::from(dir), self.current);
        }
        if let Some(dir) = self.state_dir.filter(|dir| !dir.is_empty()) {
            return Self::full(PathBuf::from(dir), self.current);
        }
        if let Some(file) = self.config.filter(|file| !file.is_empty()) {
            return Self::folder_of(PathBuf::from(file));
        }
        self.home
            .map(|home| StateDir::in_home(&home))
            .ok_or(StateDirError::NoHome)
    }

    fn full(folder: PathBuf, current: Option<PathBuf>) -> Result<StateDir, StateDirError> {
        if folder.is_absolute() {
            return Ok(StateDir::new(folder));
        }
        current
            .and_then(|current| std::path::absolute(current.join(&folder)).ok())
            .map(StateDir::new)
            .ok_or(StateDirError::NoCurrentFolder(folder))
    }

    fn folder_of(config: PathBuf) -> Result<StateDir, StateDirError> {
        match config.parent() {
            Some(folder) if config.has_root() && config.ends_with(StateDir::CONFIG) => {
                Ok(StateDir::new(folder))
            }
            _ => Err(StateDirError::NotAConfigFile(config)),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(transparent)]
pub struct StateDir(PathBuf);

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct TicketWorktree {
    pub repo: RepoName,
    pub key: TicketKey,
    pub folder: PathBuf,
}

impl TicketWorktree {
    fn read(folder: PathBuf) -> Option<TicketWorktree> {
        let mut parts = folder.file_name()?.to_str()?.rsplitn(3, '-');
        let (number, project, repo) = (parts.next()?, parts.next()?, parts.next()?);
        Some(TicketWorktree {
            repo: repo.parse().ok()?,
            key: format!("{project}-{number}").parse().ok()?,
            folder,
        })
    }
}

impl StateDir {
    pub const FOLDER: &'static str = ".pr-watch";
    pub const VARIABLE: &'static str = "PRW_STATE_DIR";
    const CONFIG: &'static str = "config.json";
    const DB: &'static str = "pr-watch.db";

    pub fn new(path: impl Into<PathBuf>) -> StateDir {
        StateDir(path.into())
    }

    pub fn in_home(home: &Path) -> StateDir {
        StateDir(home.join(Self::FOLDER))
    }

    pub fn find(flag: Option<&str>) -> Result<StateDir, StateDirError> {
        Named::in_this_process(flag).state_dir()
    }

    pub fn variable_for_a_child(&self) -> Option<&Path> {
        let found_without = Named {
            state_dir: None,
            ..Named::in_this_process(None)
        }
        .state_dir()
        .is_ok_and(|found| found == *self);
        (!found_without).then_some(self)
    }

    pub fn config(&self) -> PathBuf {
        self.join(Self::CONFIG)
    }

    pub fn is_mark(name: &str) -> bool {
        [Self::CONFIG, Self::DB].contains(&name)
    }

    pub fn is_in_use(&self) -> std::io::Result<bool> {
        for mark in [self.config(), self.db()] {
            match std::fs::symlink_metadata(mark) {
                Ok(_) => return Ok(true),
                Err(why) if why.kind() == std::io::ErrorKind::NotFound => {}
                Err(why) => return Err(why),
            }
        }
        if self.is_symlink() {
            std::fs::metadata(self)?;
        }
        Ok(false)
    }

    pub fn window_layout(&self) -> PathBuf {
        self.join("window-layout.json")
    }

    pub fn app_lock(&self) -> PathBuf {
        self.join("app.lock")
    }

    pub fn rebase_lock(&self) -> PathBuf {
        self.join("rebase.lock")
    }

    pub fn push_lock(&self) -> PathBuf {
        self.join("push.lock")
    }

    pub fn comment_lock(&self) -> PathBuf {
        self.join("jira-comment.lock")
    }

    pub fn config_lock(&self) -> PathBuf {
        self.join("config.json.lock")
    }

    pub fn db(&self) -> PathBuf {
        self.join(Self::DB)
    }

    pub fn sleep_spans(&self) -> PathBuf {
        self.join("sleep-spans.json")
    }

    pub fn session_skills(&self) -> PathBuf {
        self.join("session-skills")
    }

    pub fn session_agents_root(&self) -> PathBuf {
        self.join("session-agents")
    }

    pub fn session_agents(&self, id: &SessionId) -> PathBuf {
        self.session_agents_root().join(id.as_str())
    }

    pub fn checkouts(&self) -> PathBuf {
        self.join("checkouts")
    }

    pub fn pr_worktree(&self, pr: &PrKey) -> PathBuf {
        self.checkouts()
            .join(format!("{}-{}", pr.repo(), pr.number()))
    }

    pub fn pr_worktrees(&self) -> Vec<(RepoName, PrNumber, PathBuf)> {
        let Ok(entries) = std::fs::read_dir(self.checkouts()) else {
            return Vec::new();
        };
        let mut all: Vec<_> = entries
            .filter_map(Result::ok)
            .filter_map(|entry| {
                let name = entry.file_name().to_string_lossy().into_owned();
                let (repo, number) = name.rsplit_once('-')?;
                Some((
                    repo.parse().ok()?,
                    PrNumber::new(number.parse().ok()?),
                    entry.path(),
                ))
            })
            .collect();
        all.sort();
        all
    }

    pub fn ticket_worktree(&self, repo: &RepoName, key: &TicketKey) -> PathBuf {
        self.ticket_checkouts().join(format!("{repo}-{key}"))
    }

    pub fn ticket_worktrees(&self) -> std::io::Result<Vec<TicketWorktree>> {
        let entries = match std::fs::read_dir(self.ticket_checkouts()) {
            Ok(entries) => entries,
            Err(why) if why.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(why) => return Err(why),
        };
        let mut all: Vec<_> = entries
            .filter_map(Result::ok)
            .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
            .filter_map(|entry| TicketWorktree::read(entry.path()))
            .collect();
        all.sort();
        Ok(all)
    }

    fn ticket_checkouts(&self) -> PathBuf {
        self.checkouts().join("tickets")
    }

    pub fn session_screen(&self, id: &SessionId) -> PathBuf {
        self.join("sessions").join(format!("{id}.screen"))
    }

    pub fn session_keys(&self, id: &SessionId) -> PathBuf {
        self.join("sessions").join(format!("{id}.keys"))
    }

    pub fn session_reads(&self, id: &SessionId) -> PathBuf {
        self.join("sessions").join(format!("{id}.reads"))
    }

    pub fn tickets(&self) -> PathBuf {
        self.join("tickets")
    }

    pub fn tokens(&self) -> PathBuf {
        self.join("tokens")
    }

    pub fn ticket_work(&self, key: &TicketKey) -> PathBuf {
        self.tickets().join(key.as_str())
    }

    pub fn ticket_work_for(&self, key: &str) -> PathBuf {
        if let Ok((ticket, _)) = TicketKey::parse_unit(key) {
            return self.ticket_work(&ticket);
        }
        let mut safe: String = key
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '#') {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        if safe.is_empty() {
            safe.push('_');
        }
        self.tickets().join(safe)
    }

    pub fn chat_folder(&self, id: &str) -> PathBuf {
        self.join("chats").join(id)
    }

    pub fn logs(&self) -> PathBuf {
        self.join("logs")
    }

    pub fn log(&self, name: &str) -> PathBuf {
        self.logs().join(format!("{name}.log"))
    }

    pub fn rotate_lock(&self) -> PathBuf {
        self.logs().join("rotate.lock")
    }

    pub fn archive(&self) -> PathBuf {
        self.logs().join("archive")
    }

    pub fn turn_scratch(&self) -> PathBuf {
        let dir = self.join("scratch");
        if let Err(why) = std::fs::create_dir_all(&dir) {
            eprintln!("statedir: creating {}: {why}", dir.display());
        }
        dir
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

#[cfg(any(test, feature = "mocks"))]
pub fn fresh_dir(stem: &str) -> PathBuf {
    let name: String = stem
        .chars()
        .map(|c| if r#"<>:"/\|?*"#.contains(c) { '-' } else { c })
        .collect();
    let dir = std::env::temp_dir().join(format!("{name}-{}", std::process::id()));
    if let Err(err) = std::fs::remove_dir_all(&dir) {
        assert_eq!(
            err.kind(),
            std::io::ErrorKind::NotFound,
            "{}: {err}",
            dir.display()
        );
    }
    std::fs::create_dir_all(&dir).unwrap_or_else(|err| panic!("{}: {err}", dir.display()));
    dir
}

#[cfg(all(unix, any(test, feature = "mocks")))]
pub fn program_file(path: &Path, script: &str) {
    use std::os::unix::fs::PermissionsExt;
    crate::safefile::SafeFile::write(path, script.as_bytes())
        .unwrap_or_else(|err| panic!("{}: {err}", path.display()));
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))
        .unwrap_or_else(|err| panic!("{}: {err}", path.display()));
}

#[cfg(test)]
#[path = "tests/statedir.rs"]
mod tests;
