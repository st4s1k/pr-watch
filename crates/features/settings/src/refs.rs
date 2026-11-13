//! The reference repos (`reference_repos`: local folders, git or a docs folder with no git): which they are, what the
//! last syncs recorded in `<state folder>/refs.json`, and their fetch. A fetch moves only origin/<default branch>, never the
//! work tree, the index, HEAD, a local branch, another remote branch, a tag or FETCH_HEAD: the folders have your work.
use prw_core::statedir::StateDir;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{json, Map, Value};

use crate::file::{expand, read_raw};
use crate::refdocs;
use crate::refsync::git;
use crate::Error;

pub use crate::refsread::{forget_reads, noted, reads_of, Reads};
pub use crate::refsync::{changed, commit_read, fetch_now, label, line, sync};

pub(crate) const STATE: &str = "refs.json";
pub(crate) const FETCH: [&str; 6] = [
    "fetch",
    "--quiet",
    "--no-tags",
    "--no-recurse-submodules",
    "--refmap=",
    "--no-write-fetch-head",
];

/// What a reference folder is, and so how it is read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A git repo, read at its latest main.
    Git,
    /// A folder with no git, read live from disk; a hash of its files stands for its commit.
    Docs,
}

impl Kind {
    /// The kind of the folder at `path`, or why it cannot be read. The one check Settings and the sync share.
    pub fn at(path: &str) -> Result<Kind, Error> {
        if !Path::new(path).is_dir() {
            return Err("folder not found".into());
        }
        match git(path, &["rev-parse", "--show-prefix"]) {
            Ok(inside) if inside.is_empty() => Ok(Kind::Git),
            Ok(inside) => Err(Error::Refused(format!(
                "not the top of a git repository (it is {} inside one)",
                inside.trim_end_matches('/')
            ))),
            Err(_) if Path::new(path).join(".git").exists() => Err("not a git repository".into()),
            Err(_) => fs::read_dir(path)
                .map(|_| Kind::Docs)
                .map_err(|_| "folder cannot be read".into()),
        }
    }

    /// The kind a record says; a record from before the kinds is a git repo.
    pub fn of(record: &Value) -> Kind {
        if record["kind"] == Kind::Docs.word() {
            Kind::Docs
        } else {
            Kind::Git
        }
    }

    /// The word a record keeps for it.
    pub fn word(self) -> &'static str {
        match self {
            Kind::Git => "git",
            Kind::Docs => "docs",
        }
    }

    /// What a read of `path` is noted at: the repo's `tip` commit for git, the file's own hash for docs.
    pub fn read_at(self, folder: &str, tip: &str, path: &str) -> String {
        match self {
            Kind::Git => tip.to_string(),
            Kind::Docs => refdocs::file_hash(folder, path),
        }
    }
}

/// One repo as the last sync left it.
pub(crate) fn blank(path: &str, name: &str) -> Value {
    json!({"name": name, "path": path, "branch": null, "sha": null, "web": null, "fetchedAt": null, "error": null, "failedAt": null})
}

/// (folder, its name), each configured folder once; the name is its last part, or as many parts as tell it from the
/// others.
pub fn folders(state_dir: &StateDir) -> Vec<(String, String)> {
    let raw = read_raw(state_dir).ok().flatten().unwrap_or_default();
    let (mut paths, mut real): (Vec<String>, Vec<PathBuf>) = (Vec::new(), Vec::new());
    for path in raw["reference_repos"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
    {
        let folder = expand(path);
        let canon = fs::canonicalize(&folder).unwrap_or_else(|_| folder.clone());
        if !real.contains(&canon) {
            real.push(canon);
            paths.push(folder.to_string_lossy().trim_end_matches('/').to_string());
        }
    }
    let last = |folder: &str, size: usize| {
        folder
            .rsplit('/')
            .take(size)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect::<Vec<_>>()
            .join("/")
    };
    paths
        .iter()
        .map(|path| {
            let depth = path.matches('/').count().max(1);
            let name = (1..=depth).map(|size| last(path, size)).find(|name| {
                !paths.iter().any(|other| {
                    other != path && last(other, name.matches('/').count() + 1) == *name
                })
            });
            (path.clone(), name.unwrap_or_else(|| path.clone()))
        })
        .collect()
}

pub(crate) fn saved(state_dir: &StateDir) -> Map<String, Value> {
    fs::read_to_string(state_dir.join(STATE))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// One record per configured repo, as the last sync left it. Reads no git and no network.
pub fn status(state_dir: &StateDir) -> Vec<Value> {
    let known = saved(state_dir);
    folders(state_dir)
        .into_iter()
        .map(|(path, name)| {
            let mut record = blank(&path, &name);
            for (key, value) in known
                .get(&path)
                .and_then(Value::as_object)
                .into_iter()
                .flatten()
            {
                record[key.as_str()] = value.clone();
            }
            record["name"] = json!(name);
            record
        })
        .collect()
}

/// The folder and name of a configured repo, by its name or its path.
pub fn find(state_dir: &StateDir, key: &str) -> Result<(String, String), Error> {
    let repos = folders(state_dir);
    let typed = expand(key)
        .to_string_lossy()
        .trim_end_matches('/')
        .to_string();
    repos
        .iter()
        .find(|(path, name)| key == name || typed == *path)
        .cloned()
        .ok_or_else(|| {
            let known = repos
                .iter()
                .map(|(_, name)| name.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            Error::NoRefRepo {
                key: key.to_string(),
                known: if known.is_empty() {
                    "none (Settings → Reference repos)".into()
                } else {
                    known
                },
            }
        })
}
