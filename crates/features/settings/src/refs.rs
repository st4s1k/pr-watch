//! The reference repos (`reference_repos`: local git folders, e.g. an architecture repo): which they are, what the last
//! syncs recorded in `<state folder>/refs.json`, and their fetch. A fetch moves only origin/<default branch>, never the
//! work tree, the index, HEAD, a local branch, another remote branch, a tag or FETCH_HEAD: the folders have your work.
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{json, Map, Value};

use crate::file::{expand, read_raw};

pub use crate::refsread::{forget_reads, noted, reads_of, Reads};
pub use crate::refsync::{changed, commit_read, fetch_now, line, sync};

pub(crate) const STATE: &str = "refs.json";
pub(crate) const FETCH: [&str; 6] = [
    "fetch",
    "--quiet",
    "--no-tags",
    "--no-recurse-submodules",
    "--refmap=",
    "--no-write-fetch-head",
];

/// One repo as the last sync left it.
pub(crate) fn blank(path: &str, name: &str) -> Value {
    json!({"name": name, "path": path, "branch": null, "sha": null, "web": null, "fetchedAt": null, "error": null, "failedAt": null})
}

/// (folder, its name), each configured folder once; the name is its last part, or as many parts as tell it from the
/// others.
pub fn folders(state_dir: &Path) -> Vec<(String, String)> {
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

pub(crate) fn saved(state_dir: &Path) -> Map<String, Value> {
    fs::read_to_string(state_dir.join(STATE))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// One record per configured repo, as the last sync left it. Reads no git and no network.
pub fn status(state_dir: &Path) -> Vec<Value> {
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
pub fn find(state_dir: &Path, key: &str) -> Result<(String, String), String> {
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
            format!(
                "no reference repo {key}; known: {}",
                if known.is_empty() {
                    "none (Settings → Reference repos)"
                } else {
                    &known
                }
            )
        })
}
