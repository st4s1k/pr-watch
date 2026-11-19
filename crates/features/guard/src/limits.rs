//! What one session may: its kind, the folders it works in, and the Jira keys it comments on. They travel in the hook's
//! command line, out of the session's reach.
use std::path::{Component, Path, PathBuf};

use serde::Deserialize;

use prw_core::action::Word;
use prw_core::session::Kind;

use crate::kinds::{self, Spec};
use crate::Error;

#[derive(Deserialize)]
struct Raw {
    kind: String,
    #[serde(default)]
    folders: Vec<String>,
    /// Folders it may only read (`~` is home); a link in one that leads out of it (a skill linked from PR Watch's
    /// own folder) is read too.
    #[serde(default)]
    read: Vec<String>,
    #[serde(default)]
    jira_keys: Vec<String>,
    /// A file of more keys, one a line, that PR Watch renews at each check (a subtask read after the session began).
    #[serde(default)]
    keys_file: String,
    /// The tickets folder (`~` is home): a review writes its records and the ticket's `WORK.md` there.
    #[serde(default)]
    tickets_dir: String,
    /// The path `prw` was started from, so a file of that name in a worktree is no `prw`.
    #[serde(default)]
    prw: String,
}

/// The skill a review session may edit: it records its lessons there (the skill says so; the update keeps the edits).
const REVIEW_SKILL: &str = "~/.claude/skills/prw-pr-review";

/// The one file of the team's skill a review may read, never write: the team's repos, reference repos and style skill.
const TEAM_FILE: &str = "~/.claude/skills/ticket-workflow/TEAM.md";

/// For a path (as written, the home folder, the call's folder): the usage of the word that reads it, when it is in a
/// package cache.
pub type CacheUsage = fn(&str, &str, &Path) -> Option<&'static str>;

pub struct Limits {
    pub kind: Kind,
    pub spec: &'static Spec,
    folders: Vec<PathBuf>,
    readable: Vec<PathBuf>,
    /// The memory folder Claude Code gives a session started in its first folder; none when its name is not known.
    memory: Option<PathBuf>,
    pub jira_keys: Vec<String>,
    pub prw: String,
    /// Asks the package caches (`prw` wires it): the usage that reads `path`, when it is in one.
    in_cache: CacheUsage,
}

impl Limits {
    pub fn parse(json: &str, in_cache: CacheUsage) -> Result<Limits, Error> {
        let raw: Raw = serde_json::from_str(json).map_err(Error::Limits)?;
        let kind = kinds::parse(&raw.kind).ok_or_else(|| Error::NoKind {
            kind: raw.kind.clone(),
            names: kinds::names(),
        })?;
        let skill = REVIEW_SKILL.to_string();
        let folders: Vec<PathBuf> = raw
            .folders
            .iter()
            .chain(std::iter::once(
                &std::env::temp_dir().to_string_lossy().into_owned(),
            ))
            .chain(
                Some(&raw.tickets_dir)
                    .filter(|dir| !dir.is_empty() && matches!(kind, Kind::Review)),
            )
            .chain(matches!(kind, Kind::Review).then_some(&skill))
            .map(|folder| resolve(&expand(folder), Path::new("/")))
            .collect();
        let readable = folders
            .iter()
            .cloned()
            .chain(
                matches!(kind, Kind::Review).then(|| resolve(&expand(TEAM_FILE), Path::new("/"))),
            )
            .chain(
                raw.read
                    .iter()
                    .flat_map(|folder| with_links(&resolve(&expand(folder), Path::new("/")))),
            )
            .collect();
        Ok(Limits {
            kind,
            spec: kinds::spec(kind),
            memory: folders.first().and_then(|start| memory_folder(start)),
            folders,
            readable,
            jira_keys: each_once(raw.jira_keys.into_iter().chain(more_keys(&raw.keys_file))),
            prw: raw.prw,
            in_cache,
        })
    }

    /// True when `path` (as the session wrote it, from `cwd`) is inside the folders it may write in.
    pub fn may_write(&self, path: &str, cwd: &Path) -> bool {
        inside(&resolve(&expand(path), cwd), &self.folders)
    }

    /// True when `path` is in the memory folder Claude Code keeps for the folder it started in: the one place under
    /// Claude Code's config folder it may write.
    pub fn is_own_memory(&self, path: &str, cwd: &Path) -> bool {
        self.memory
            .as_ref()
            .is_some_and(|memory| resolve(&expand(path), cwd).starts_with(memory))
    }

    /// The refusal of a read of `path` outside its folders; a path in a package cache names `prw libfile`, where the
    /// kind has that word.
    pub(crate) fn outside_read(&self, path: &str, cwd: &Path) -> Error {
        let mut line = format!("{path} is outside your folders; read only inside them");
        let home = dirs_home().map(|home| home.to_string_lossy().into_owned());
        if kinds::has_word(self.kind, Word::Libfile) {
            if let Some(usage) = home.and_then(|home| (self.in_cache)(path, &home, cwd)) {
                line.push_str(&format!("; it is in a package cache: {usage}"));
            }
        }
        Error::Refused(line)
    }

    /// True when `path` is inside the folders it may read, or is `/dev/null`, which holds nothing.
    pub fn may_read(&self, path: &str, cwd: &Path) -> bool {
        let path = resolve(&expand(path), cwd);
        path == Path::new("/dev/null") || inside(&path, &self.readable)
    }
}

impl Limits {
    /// True when `path` is in a folder Claude Code keeps for this session's output to read: the
    /// `tool-results` folder, `~/.claude/projects/<project>/<session>/tool-results/` (where a big output is saved and
    /// the Read tool is pointed), and the `tasks` folder, `/tmp/claude-<uid>/<project>/<session>/tasks/` (where a
    /// background command's output is), and its own scratchpad (see `is_own_scratchpad`, which also may be written).
    /// Nothing else under `~/.claude` is, and no sibling session's folder.
    pub fn is_own_tool_output(&self, path: &str, cwd: &Path, session: Option<&str>) -> bool {
        in_saved_results(path, cwd, session)
            || in_own_temp_folder(path, cwd, session, "tasks")
            || self.is_own_scratchpad(path, cwd, session)
    }

    /// True when `path` is in the scratchpad Claude Code keeps for this session, `/tmp/claude-<uid>/<project>/<session>/scratchpad/`:
    /// the only place outside its folders it may write. A sibling session's scratchpad is not.
    pub fn is_own_scratchpad(&self, path: &str, cwd: &Path, session: Option<&str>) -> bool {
        in_own_temp_folder(path, cwd, session, "scratchpad")
    }
}

/// `<config folder>/projects/<start folder, each sign but a letter or digit a "-">/memory`. Claude Code shortens a name over
/// 200 signs with a hash that is not known here: such a session gets none.
fn memory_folder(start: &Path) -> Option<PathBuf> {
    let name: String = start
        .to_string_lossy()
        .chars()
        .map(|sign| {
            if sign.is_ascii_alphanumeric() {
                sign
            } else {
                '-'
            }
        })
        .collect();
    let config = std::env::var_os("CLAUDE_CONFIG_DIR")
        .map(PathBuf::from)
        .or_else(|| dirs_home().map(|home| home.join(".claude")))?;
    (name.len() <= 200).then(|| {
        resolve(
            &config.join("projects").join(name).join("memory"),
            Path::new("/"),
        )
    })
}

/// The keys in the file PR Watch renews for the session, one a line; none when there is no file.
fn more_keys(file: &str) -> Vec<String> {
    if file.is_empty() {
        return Vec::new();
    }
    std::fs::read_to_string(file)
        .unwrap_or_default()
        .lines()
        .map(str::trim)
        .filter(|key| !key.is_empty())
        .map(String::from)
        .collect()
}

/// Each key once, in the order given: the keys file repeats the ticket's own key.
fn each_once(keys: impl Iterator<Item = String>) -> Vec<String> {
    let mut once: Vec<String> = Vec::new();
    for key in keys {
        if !once.iter().any(|one| one.eq_ignore_ascii_case(&key)) {
            once.push(key);
        }
    }
    once
}

/// `path` is in `~/.claude/projects/<project>/<session>/tool-results/` of this session.
fn in_saved_results(path: &str, cwd: &Path, session: Option<&str>) -> bool {
    let (Some(session), Some(home)) = (session.filter(|id| !id.is_empty()), dirs_home()) else {
        return false;
    };
    let projects = resolve(&home.join(".claude/projects"), Path::new("/"));
    let resolved = resolve(&expand(path), cwd);
    let Ok(rest) = resolved.strip_prefix(&projects) else {
        return false;
    };
    let parts: Vec<_> = rest.components().collect();
    parts.len() > 3 && parts[1].as_os_str() == session && parts[2].as_os_str() == "tool-results"
}

/// `path` is in `/tmp/claude-<uid>/<project>/<session>/<folder>/` of this session.
fn in_own_temp_folder(path: &str, cwd: &Path, session: Option<&str>, folder: &str) -> bool {
    let Some(session) = session.filter(|id| !id.is_empty()) else {
        return false;
    };
    let root = resolve(Path::new("/tmp"), Path::new("/"));
    let resolved = resolve(&expand(path), cwd);
    let Ok(rest) = resolved.strip_prefix(&root) else {
        return false;
    };
    let parts: Vec<_> = rest.components().collect();
    parts.len() > 4
        && parts[0]
            .as_os_str()
            .to_string_lossy()
            .starts_with("claude-")
        && parts[2].as_os_str() == session
        && parts[3].as_os_str() == folder
}

/// The folder, and where each link directly in it leads.
fn with_links(folder: &Path) -> Vec<PathBuf> {
    let links = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_symlink()))
        .filter_map(|entry| entry.path().canonicalize().ok());
    std::iter::once(folder.to_path_buf()).chain(links).collect()
}

fn inside(path: &Path, folders: &[PathBuf]) -> bool {
    folders.iter().any(|folder| path.starts_with(folder))
}

/// `~` is the home folder.
pub(crate) fn expand(path: &str) -> PathBuf {
    match (path.strip_prefix("~/"), dirs_home()) {
        (Some(rest), Some(home)) => home.join(rest),
        (None, Some(home)) if path == "~" => home,
        _ => PathBuf::from(path),
    }
}

fn dirs_home() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
}

/// The path made absolute from `cwd`, its `..` taken out, and its deepest existing part with symlinks followed.
fn resolve(path: &Path, cwd: &Path) -> PathBuf {
    let mut clean = PathBuf::new();
    for part in cwd.join(path).components() {
        match part {
            Component::ParentDir => {
                clean.pop();
            }
            Component::CurDir => {}
            other => clean.push(other),
        }
    }
    let mut rest = Vec::new();
    let mut head = clean.clone();
    loop {
        if let Ok(real) = head.canonicalize() {
            return rest.iter().rev().fold(real, |path, part| path.join(part));
        }
        match (head.file_name().map(|name| name.to_owned()), head.parent()) {
            (Some(name), Some(parent)) => {
                rest.push(name);
                head = parent.to_path_buf();
            }
            _ => return clean,
        }
    }
}
