use std::fmt::Write as _;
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
}

const REVIEW_SKILL: &str = "~/.claude/skills/prw-pr-review";

const TEAM_FILE: &str = "~/.claude/skills/ticket-workflow/TEAM.md";

pub type CacheUsage = fn(&str, &str, &Path) -> Option<&'static str>;
pub type RefRepo = fn(&Path) -> Option<String>;
pub type Tracked = fn(&Path) -> bool;

pub struct Limits {
    pub kind: Kind,
    pub spec: &'static Spec,
    folders: Vec<PathBuf>,
    readable: Vec<PathBuf>,
    memory: Option<PathBuf>,
    pub jira_keys: Vec<String>,
    pub prw: String,
    in_cache: CacheUsage,
    in_ref: RefRepo,
    tracked: Tracked,
}

impl Limits {
    pub fn parse(
        json: &str,
        in_cache: CacheUsage,
        in_ref: RefRepo,
        tracked: Tracked,
    ) -> Result<Limits, Error> {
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
            .chain(
                lines_of(&raw.reads_file)
                    .iter()
                    .map(|place| resolve(&expand(place), Path::new("/"))),
            )
            .collect();
        Ok(Limits {
            kind,
            spec: kinds::spec(kind),
            memory: folders.first().and_then(|start| memory_folder(start)),
            folders,
            readable,
            jira_keys: each_once(raw.jira_keys.into_iter().chain(lines_of(&raw.keys_file))),
            prw: raw.prw,
            in_cache,
            in_ref,
            tracked,
        })
    }

    pub fn may_write(&self, path: &str, cwd: &Path) -> bool {
        inside(&resolve(&expand(path), cwd), &self.folders)
    }

    pub fn is_tracked(&self, path: &str, cwd: &Path) -> bool {
        (self.tracked)(&resolve(&expand(path), cwd))
    }

    pub fn is_own_memory(&self, path: &str, cwd: &Path) -> bool {
        self.memory
            .as_ref()
            .is_some_and(|memory| resolve(&expand(path), cwd).starts_with(memory))
    }

    pub(crate) fn ref_repo_line(&self, path: &str, cwd: &Path) -> Option<String> {
        if !self.spec.has_form(Word::Read, "refs") {
            return None;
        }
        let resolved = resolve(&expand(path), cwd);
        let repo = (self.in_ref)(&resolved)?;
        Some(format!(
            "it is a reference repo: use `prw read refs ls {repo} [<dir>]`, `prw read refs show {repo} <path>` or `prw read refs grep <pattern> {repo}`"
        ))
    }

    pub(crate) fn outside_read(&self, path: &str, cwd: &Path) -> Error {
        let mut line = format!("{path} is outside your folders; read only inside them");
        let home = dirs_home().map(|home| home.to_string_lossy().into_owned());
        if kinds::has_word(self.kind, Word::Libfile) {
            if let Some(usage) = home.and_then(|home| (self.in_cache)(path, &home, cwd)) {
                let _ = write!(line, "; it is in a package cache: {usage}");
                return Error::NoGap(line);
            }
        }
        if let Some(tail) = self.ref_repo_line(path, cwd) {
            let _ = write!(line, "; {tail}");
            return Error::NoGap(line);
        }
        Error::Refused(line)
    }

    pub fn may_read(&self, path: &str, cwd: &Path) -> bool {
        let path = resolve(&expand(path), cwd);
        path == Path::new("/dev/null") || inside(&path, &self.readable)
    }
}

impl Limits {
    pub fn is_own_tool_output(&self, path: &str, cwd: &Path, session: Option<&str>) -> bool {
        in_saved_results(path, cwd, session)
            || in_own_temp_folder(path, cwd, session, "tasks")
            || self.is_own_scratchpad(path, cwd, session)
    }

    pub fn is_own_scratchpad(&self, path: &str, cwd: &Path, session: Option<&str>) -> bool {
        in_own_temp_folder(path, cwd, session, "scratchpad")
    }
}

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

pub(crate) fn resolve(path: &Path, cwd: &Path) -> PathBuf {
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
        match (
            head.file_name().map(std::borrow::ToOwned::to_owned),
            head.parent(),
        ) {
            (Some(name), Some(parent)) => {
                rest.push(name);
                head = parent.to_path_buf();
            }
            _ => return clean,
        }
    }
}
