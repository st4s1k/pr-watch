use prw_types::binary::Binary;
use prw_types::computer::Computer;
use prw_types::hostpath::HostPath;
use prw_types::statedir::StateDir;
use prw_types::System;
use std::fmt::Write as _;
use std::path::{Component, Path, PathBuf};

use serde::Deserialize;

use prw_action::action::Word;
use prw_core::cli::claude::Claude;
use prw_core::cli::ownpath::OwnPath;
use prw_core::cli::Cli;
use prw_core::session::Kind;

use crate::kinds::{self, Spec};
use crate::Error;

#[derive(Deserialize)]
struct Raw {
    kind: String,
    #[serde(default)]
    folders: Vec<String>,
    #[serde(default)]
    read: Vec<String>,
    #[serde(default)]
    jira_keys: Vec<String>,
    #[serde(default)]
    keys_file: String,
    #[serde(default)]
    reads_file: String,
    #[serde(default)]
    tickets_dir: String,
    #[serde(default)]
    prw: String,
    #[serde(default)]
    orchestrator: bool,
    #[serde(default)]
    read_only: bool,
}

pub(crate) fn skills_dir() -> PathBuf {
    prw_core::claude::skills_folder().unwrap_or_else(|| expand("~/.claude/skills"))
}

pub type CacheUsage = fn(&str, &str, &Path) -> Option<&'static str>;
pub type Locate = fn(&Path) -> Option<Place>;
pub type Tracked = fn(&Path) -> bool;

pub enum Place {
    Ref(String),
    Watched(String),
    Checkouts,
    TicketNotes,
}

pub struct Limits {
    pub kind: Kind,
    pub spec: &'static Spec,
    pub cli: Cli,
    pub orchestrator: bool,
    pub read_only: bool,
    folders: Vec<PathBuf>,
    readable: Vec<PathBuf>,
    memory: Option<PathBuf>,
    pub jira_keys: Vec<String>,
    pub prw: String,
    in_cache: CacheUsage,
    locate: Locate,
    tracked: Tracked,
}

impl Limits {
    pub fn parse(
        cli: Cli,
        json: &str,
        in_cache: CacheUsage,
        locate: Locate,
        tracked: Tracked,
    ) -> Result<Limits, Error> {
        let raw: Raw = serde_json::from_str(json).map_err(Error::Limits)?;
        let kind = kinds::parse(&raw.kind).ok_or_else(|| Error::NoKind {
            kind: raw.kind.clone(),
            names: kinds::names(),
        })?;
        let skills = skills_dir();
        let anchor = raw
            .folders
            .first()
            .or_else(|| raw.read.first())
            .map_or_else(
                || PathBuf::from("/"),
                |folder| HostPath::root_of(&expand(folder)),
            );
        let folders: Vec<PathBuf> = if raw.read_only {
            Vec::new()
        } else {
            raw.folders
                .iter()
                .map(|folder| resolve(&expand(folder), &anchor))
                .collect()
        };
        let readable = folders
            .iter()
            .cloned()
            .chain(
                Some(&raw.tickets_dir)
                    .filter(|dir| !raw.read_only && !dir.is_empty() && matches!(kind, Kind::Review))
                    .map(|folder| resolve(&expand(folder), &anchor)),
            )
            .chain(
                (!raw.read_only && matches!(kind, Kind::Review))
                    .then(|| resolve(&skills.join("prw-pr-review"), &anchor)),
            )
            .chain(
                (!raw.read_only && matches!(kind, Kind::Review))
                    .then(|| resolve(&skills.join("ticket-workflow/TEAM.md"), &anchor)),
            )
            .chain(
                raw.read
                    .iter()
                    .flat_map(|folder| with_links(&resolve(&expand(folder), &anchor))),
            )
            .chain(
                lines_of(&raw.reads_file)
                    .iter()
                    .map(|place| resolve(&expand(place), &anchor)),
            )
            .collect();
        Ok(Limits {
            kind,
            spec: kinds::spec(kind),
            cli,
            orchestrator: raw.orchestrator,
            read_only: raw.read_only,
            memory: folders
                .first()
                .and_then(|start| cli.provider().memory_folder(start))
                .map(|path| resolve(&path, &anchor)),
            folders,
            readable,
            jira_keys: each_once(raw.jira_keys.into_iter().chain(lines_of(&raw.keys_file))),
            prw: raw.prw,
            in_cache,
            locate,
            tracked,
        })
    }

    pub fn may_write(&self, path: &str, cwd: &Path) -> bool {
        in_folders(path, cwd, &self.folders)
    }

    pub fn owns_folder_under(&self, base: &Path, path: &Path) -> bool {
        self.folders.iter().any(|folder| {
            HostPath::is_under(folder, base)
                && !HostPath::same(folder, base)
                && HostPath::is_under(path, folder)
        })
    }

    pub(crate) fn holds_own_folder(&self, path: &str, cwd: &Path) -> bool {
        let expanded = expand(path);
        let targets = [resolve(&expanded, cwd), clean(&expanded, cwd)];
        self.folders.iter().any(|folder| {
            targets
                .iter()
                .any(|target| HostPath::is_under(folder, target))
        })
    }

    pub fn is_tracked(&self, path: &str, cwd: &Path) -> bool {
        (self.tracked)(&resolve(&expand(path), cwd))
    }

    pub fn is_own_memory(&self, path: &str, cwd: &Path) -> bool {
        self.memory
            .as_ref()
            .is_some_and(|memory| HostPath::is_under(&resolve(&expand(path), cwd), memory))
    }

    pub(crate) fn ref_repo_line(&self, path: &str, cwd: &Path) -> Option<String> {
        if !self.spec.has_form(Word::Read, "refs") {
            return None;
        }
        let resolved = resolve(&expand(path), cwd);
        let Some(Place::Ref(repo)) = (self.locate)(&resolved) else {
            return None;
        };
        let bin = self.kind.binary();
        Some(format!(
            "it is a reference repo: use `{bin} read refs ls {repo} [<dir>]`, `{bin} read refs show {repo} <path>` or `{bin} read refs grep <pattern> {repo}`"
        ))
    }

    fn watched_ways(&self, repo: &str) -> Vec<String> {
        let allows_code = self
            .spec
            .words
            .iter()
            .any(|word| word.name == Word::Read && word.forms.contains(&"code"));
        if !allows_code {
            return Vec::new();
        }
        let bin = self.kind.binary();
        vec![
            format!("`{bin} read code {repo} show <path>`"),
            format!("`{bin} read code {repo} <pattern>`"),
        ]
    }

    pub(crate) fn outside_read(&self, path: &str, cwd: &Path) -> Error {
        let mut line = format!("{path} is outside your folders; read only inside them");
        let expanded = expand(path);
        let resolved = resolve(&expanded, cwd);
        let home = Computer::user_dir().map(|home| home.to_string_lossy().into_owned());
        if kinds::has_word(self.kind, Word::Libfile) {
            if let Some(usage) = home.and_then(|home| (self.in_cache)(path, &home, cwd)) {
                let _ = write!(line, "; it is in a package cache: {}", Binary::said(usage));
                return Error::NoGap(line);
            }
        }
        if is_under_skills(&expanded, &resolved, cwd) {
            return Error::KeptOff(line);
        }
        if Claude::is_temp_root(&resolved) {
            return Error::KeptOff(format!(
                "{path} is outside your folders; it holds every session's temporary files: read only your own scratchpad"
            ));
        }
        match (self.locate)(&resolved) {
            Some(Place::Ref(_)) => {
                if let Some(tail) = self.ref_repo_line(path, cwd) {
                    let _ = write!(line, "; {tail}");
                    return Error::NoGap(line);
                }
                Error::Refused(line)
            }
            Some(Place::Checkouts) => Error::KeptOff(match self.folders.first() {
                Some(own) => format!(
                    "{path} is outside your folders; it holds every session's checkout: work in your own folder, {}",
                    own.display()
                ),
                None => format!(
                    "{path} is outside your folders; it holds every session's checkout"
                ),
            }),
            Some(Place::TicketNotes) => Error::KeptOff(format!(
                "{path} is outside your folders; it holds every ticket's notes: read only your own ticket's folder"
            )),
            Some(Place::Watched(repo)) => {
                let ways = self.watched_ways(&repo);
                let clone = format!(
                    "{path} is outside your folders; it is the clone of the watched repo {repo}"
                );
                Error::KeptOff(if ways.is_empty() {
                    format!("{clone}, closed to this session")
                } else {
                    format!("{clone}: read it with {}", ways.join(" or "))
                })
            }
            _ => Error::Refused(line),
        }
    }

    fn tokens_dirs(cwd: &Path, state_dir: Option<&StateDir>) -> Vec<PathBuf> {
        let anchor = HostPath::root_of(cwd);
        let mut dirs = vec![resolve(&expand("~/.pr-watch/tokens"), &anchor)];
        if let Some(dir) = state_dir {
            dirs.push(resolve(&dir.tokens(), &anchor));
        }
        if let Ok(dir) = StateDir::find(None) {
            dirs.push(resolve(&dir.tokens(), &anchor));
        }
        dirs
    }

    pub fn is_tokens_path(path: &str, cwd: &Path, state_dir: Option<&StateDir>) -> bool {
        let resolved = resolve(&expand(path), cwd);
        let tokens_dirs = Self::tokens_dirs(cwd, state_dir);
        if inside(&resolved, &tokens_dirs) {
            return true;
        }
        let mut prefix = PathBuf::new();
        for part in resolved.components() {
            if part.as_os_str().eq_ignore_ascii_case("tokens")
                && !prefix.as_os_str().is_empty()
                && tokens_dirs
                    .iter()
                    .any(|dir| HostPath::is_under(dir, &prefix))
            {
                return true;
            }
            prefix.push(part);
        }
        false
    }

    pub fn contains_tokens_dir(path: &str, cwd: &Path, state_dir: Option<&StateDir>) -> bool {
        let resolved = resolve(&expand(path), cwd);
        Self::tokens_dirs(cwd, state_dir)
            .iter()
            .any(|dir| HostPath::is_under(dir, &resolved))
    }

    pub fn has_tokens_component(path: &str, cwd: &Path) -> bool {
        let expanded = expand(path);
        [resolve(&expanded, cwd), clean(&expanded, cwd)]
            .iter()
            .any(|candidate| {
                candidate.components().any(|part| {
                    part.as_os_str()
                        .to_string_lossy()
                        .as_bytes()
                        .get(..6)
                        .is_some_and(|head| head.eq_ignore_ascii_case(b"tokens"))
                })
            })
    }

    pub fn is_null_device(system: System, path: &str) -> bool {
        path == "/dev/null" || (system == System::Windows && path.eq_ignore_ascii_case("nul"))
    }

    pub fn may_read_in(&self, path: &str, cwd: &Path, state_dir: Option<&StateDir>) -> bool {
        if Self::is_tokens_path(path, cwd, state_dir) {
            return false;
        }
        if Self::is_null_device(System::current(), path) {
            return true;
        }
        let path = resolve(&expand(path), cwd);
        !Claude::is_temp_root(&path) && inside(&path, &self.readable)
    }

    #[cfg(test)]
    pub fn may_read(&self, path: &str, cwd: &Path) -> bool {
        self.may_read_in(path, cwd, None)
    }
}

impl Limits {
    pub fn is_own_tool_output(
        &self,
        path: &str,
        cwd: &Path,
        session: Option<&prw_types::ConversationId>,
    ) -> bool {
        let resolved = resolve(&expand(path), cwd);
        self.cli
            .provider()
            .owns_path(OwnPath::ToolOutput, &resolved, cwd, session.cloned())
    }

    pub fn is_own_scratchpad(
        &self,
        path: &str,
        cwd: &Path,
        session: Option<&prw_types::ConversationId>,
    ) -> bool {
        let resolved = resolve(&expand(path), cwd);
        self.cli
            .provider()
            .owns_path(OwnPath::Scratchpad, &resolved, cwd, session.cloned())
    }

    pub fn scratchpad_folder(
        &self,
        cwd: &Path,
        session: Option<&prw_types::ConversationId>,
    ) -> Option<PathBuf> {
        self.cli.provider().scratchpad_folder(cwd, session.cloned())
    }
}

fn lines_of(file: &str) -> Vec<String> {
    if file.is_empty() {
        return Vec::new();
    }
    std::fs::read_to_string(file)
        .unwrap_or_default()
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(String::from)
        .collect()
}

fn each_once(keys: impl Iterator<Item = String>) -> Vec<String> {
    let mut once: Vec<String> = Vec::new();
    for key in keys {
        if !once.iter().any(|one| one.eq_ignore_ascii_case(&key)) {
            once.push(key);
        }
    }
    once
}

fn with_links(folder: &Path) -> Vec<PathBuf> {
    let links = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| prw_core::sessionskills::SessionSkills::is_link(&entry.path()))
        .filter_map(|entry| prw_types::hostpath::HostPath::canonical(&entry.path()).ok());
    std::iter::once(folder.to_path_buf()).chain(links).collect()
}

fn in_folders(path: &str, cwd: &Path, folders: &[PathBuf]) -> bool {
    let resolved = resolve(&expand(path), cwd);
    if resolved
        .components()
        .any(|part| part.as_os_str() == "session-agents")
        || Claude::is_temp_root(&resolved)
    {
        return false;
    }
    inside(&resolved, folders)
}

fn inside(path: &Path, folders: &[PathBuf]) -> bool {
    folders
        .iter()
        .any(|folder| HostPath::is_under(path, folder))
}

pub(crate) fn expand(path: &str) -> PathBuf {
    Computer::expand_home(path)
}

fn is_under_skills(expanded: &Path, resolved: &Path, cwd: &Path) -> bool {
    let skills = skills_dir();
    let anchor = HostPath::root_of(cwd);
    HostPath::is_under(resolved, &resolve(&skills, &anchor))
        || HostPath::is_under_for(
            System::current(),
            &clean(expanded, cwd),
            &clean(&skills, &anchor),
        )
}

pub(crate) fn clean(path: &Path, cwd: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in cwd.join(path).components() {
        match part {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other),
        }
    }
    out
}

pub(crate) fn resolve(path: &Path, cwd: &Path) -> PathBuf {
    resolve_depth(&cwd.join(path), 0)
}

fn resolve_depth(path: &Path, depth: u8) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                if let Ok(real) = prw_types::hostpath::HostPath::canonical(&out) {
                    out = real;
                }
                out.pop();
            }
            Component::Normal(name) => {
                out.push(name);
                if let Ok(real) = prw_types::hostpath::HostPath::canonical(&out) {
                    out = real;
                } else if depth < 40 {
                    if let Ok(link) = std::fs::read_link(&out) {
                        let base = out.parent().unwrap_or(Path::new("/")).to_path_buf();
                        out = resolve_depth(&base.join(link), depth + 1);
                    }
                }
            }
            other => out.push(other),
        }
    }
    out
}
