use prw_core::config::Settings;
use prw_core::git::{Failed, Git};
use prw_core::jira::confluence;
use prw_errors::ReferenceSource;
use prw_types::hostpath::HostPath;
use prw_types::statedir::StateDir;
use prw_types::System;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{json, Map, Value};

use prw_store::store;

use crate::file::ConfigFile;
use crate::refdocs::RefDocs;
use crate::Error;

pub use crate::refsync::{label, line};
pub use prw_store::sessionreads::Reads;

pub(crate) const STATE: &str = "refs.json";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Git,
    Docs,
    Confluence,
}

impl Kind {
    pub fn at(path: &str, git: Option<&dyn Git>) -> Result<Kind, Error> {
        if confluence::is_url(path) {
            return confluence::parse_address(path)
                .map(|_| Kind::Confluence)
                .map_err(|why| Error::Refused(why.to_string()));
        }
        if !Path::new(path).is_dir() {
            return Err("folder not found".into());
        }
        let has_git = Path::new(path).join(".git").exists();
        match git.map(|git| git.prefix(Path::new(path))) {
            Some(Ok(inside)) if inside.is_empty() => Ok(Kind::Git),
            Some(Ok(inside)) => Err(Error::Refused(format!(
                "not the top of a git repository (it is {} inside one)",
                inside.trim_end_matches('/')
            ))),
            Some(Err(why)) if has_git || !is_not_a_repo(&why) => Err(why.into()),
            None if has_git => Err("not a git repository".into()),
            Some(Err(_)) | None => fs::read_dir(path)
                .map(|_| Kind::Docs)
                .map_err(|_| "folder cannot be read".into()),
        }
    }

    pub fn of(record: &Value) -> Kind {
        if record["kind"] == Kind::Docs.word() {
            Kind::Docs
        } else if record["kind"] == Kind::Confluence.word() {
            Kind::Confluence
        } else {
            Kind::Git
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Kind::Git => "git",
            Kind::Docs => "docs",
            Kind::Confluence => "confluence",
        }
    }

    pub fn read_at(self, folder: &str, tip: &str, path: &str) -> String {
        match self {
            Kind::Git | Kind::Confluence => tip.to_string(),
            Kind::Docs => RefDocs::of(folder).file_hash(path),
        }
    }
}

pub struct RefRepos<'a> {
    state_dir: &'a StateDir,
}

impl<'a> RefRepos<'a> {
    pub fn of(state_dir: &'a StateDir) -> Self {
        Self { state_dir }
    }

    pub(crate) fn blank(path: &str, name: &str) -> Value {
        json!({"name": name, "path": path, "branch": null, "sha": null, "web": null, "fetchedAt": null, "error": null, "failedAt": null})
    }

    pub fn folders(&self) -> Vec<(String, String)> {
        self.folders_with(&self.saved())
    }

    pub(crate) fn folders_with(&self, known: &Map<String, Value>) -> Vec<(String, String)> {
        let last_good = Settings::of(self.state_dir);
        Self::listed(&last_good.raw()["reference_repos"], known)
    }

    pub(crate) fn folders_read(&self) -> Result<Vec<(String, String)>, Error> {
        let raw = ConfigFile::of(self.state_dir).open()?;
        Ok(Self::listed(&raw["reference_repos"], &self.saved()))
    }

    fn listed(reference_repos: &Value, known: &Map<String, Value>) -> Vec<(String, String)> {
        let (mut paths, mut real, mut urls): (Vec<String>, Vec<PathBuf>, Vec<String>) =
            (Vec::new(), Vec::new(), Vec::new());
        for path in reference_repos
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            if confluence::is_url(path) {
                let clean = path.trim().trim_end_matches('/').to_string();
                if !urls.contains(&clean) {
                    urls.push(clean.clone());
                    paths.push(clean);
                }
                continue;
            }
            let folder = ConfigFile::expand(path);
            let canon = HostPath::canonical_or(&folder);
            if !real.iter().any(|held| HostPath::same(held, &canon)) {
                real.push(canon);
                paths.push(
                    HostPath::trim_end(System::current(), &folder.to_string_lossy()).to_string(),
                );
            }
        }
        let local_paths: Vec<&String> = paths
            .iter()
            .filter(|path| !confluence::is_url(path))
            .collect();
        let system = System::current();
        let named: Vec<(String, String)> = paths
            .iter()
            .map(|path| {
                if confluence::is_url(path) {
                    let saved_title = known
                        .get(path)
                        .and_then(|record| record["title"].as_str())
                        .map(str::trim)
                        .filter(|title| !title.is_empty())
                        .map(String::from);
                    let name = saved_title.unwrap_or_else(|| confluence::fallback_name(path));
                    return (path.clone(), name);
                }
                let depth = HostPath::parts(system, path).len().max(1);
                let name = (1..=depth)
                    .map(|size| HostPath::last(system, path, size))
                    .find(|name| {
                        let count = name.matches('/').count() + 1;
                        !local_paths.iter().any(|other| {
                            *other != path && HostPath::last(system, other, count) == *name
                        })
                    });
                (path.clone(), name.unwrap_or_else(|| path.clone()))
            })
            .collect();
        let count = |name: &str| named.iter().filter(|(_, other)| other == name).count();
        let with_space: Vec<String> = named
            .iter()
            .map(|(path, name)| {
                if confluence::is_url(path) && count(name) > 1 {
                    Self::page_name(path, name, false)
                } else {
                    name.clone()
                }
            })
            .collect();
        let count_space = |name: &str| with_space.iter().filter(|other| *other == name).count();
        named
            .iter()
            .zip(&with_space)
            .map(|((path, name), spaced)| {
                let clashes = confluence::is_url(path) && count(name) > 1;
                let unique = !clashes || count_space(spaced) == 1;
                let final_name = if unique {
                    spaced.clone()
                } else {
                    Self::page_name(path, name, true)
                };
                (path.clone(), final_name)
            })
            .collect()
    }

    fn page_name(url: &str, title: &str, with_id: bool) -> String {
        let space = url
            .split_once("/spaces/")
            .and_then(|(_, rest)| rest.split('/').next())
            .filter(|key| !key.is_empty());
        let id = confluence::parse_address(url)
            .ok()
            .map(|address| address.id);
        let tag = match (space, id, with_id) {
            (Some(space), Some(id), true) => format!("{space}/{id}"),
            (None, Some(id), _) => id,
            (Some(space), _, _) => space.to_string(),
            (None, None, _) => return url.to_string(),
        };
        format!("{title} ({tag})")
    }

    pub(crate) fn saved(&self) -> Map<String, Value> {
        fs::read_to_string(self.state_dir.join(STATE))
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    pub fn status(&self) -> Vec<Value> {
        self.records_of(self.folders())
    }

    pub(crate) fn status_read(&self) -> Result<Vec<Value>, Error> {
        Ok(self.records_of(self.folders_read()?))
    }

    fn records_of(&self, folders: Vec<(String, String)>) -> Vec<Value> {
        let known = self.saved();
        folders
            .into_iter()
            .map(|(path, name)| {
                let mut record = Self::blank(&path, &name);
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

    pub fn find(&self, key: &str) -> Result<(String, String), Error> {
        let repos = self.folders_read()?;
        let typed = if confluence::is_url(key) {
            key.trim().trim_end_matches('/').to_string()
        } else {
            HostPath::trim_end(
                System::current(),
                &ConfigFile::expand(key).to_string_lossy(),
            )
            .to_string()
        };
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
                        "none (Settings › Repos & rules › Reference repos)".into()
                    } else {
                        known
                    },
                }
            })
    }

    pub(crate) fn told(&self, record: &Value) {
        let name = record["name"].as_str().unwrap_or_default();
        let source = ReferenceSource { name }.to_string();
        let Some(why) = record["error"].as_str() else {
            return prw_errors::Record::recovered(self.state_dir, &source);
        };
        let reads = !record["sha"].is_null();
        let meanwhile = if reads {
            "Reviews read its last good fetch."
        } else {
            "Reviews cannot read it."
        };
        let mut error = prw_errors::Report::new(
            &source,
            if reads { "warning" } else { "error" },
            &format!("{name}: {why}"),
        );
        error.detail = record["path"].as_str().map(String::from);
        error.repo = Some(name.to_string());
        let hint = if Kind::of(record) == Kind::Confluence {
            format!(
                "{meanwhile} Check your Jira login and the page address, then Settings › Repos & rules › Reference repos › Fetch now."
            )
        } else {
            format!(
                "{meanwhile} Check the folder and its access to origin, then Settings › Repos & rules › Reference repos › Fetch now."
            )
        };
        error.fix_hint = Some(hint);
        error.recovers = true;
        error.send(self.state_dir);
    }

    pub(crate) fn close_removed(&self, kept: &[(String, String)]) {
        if !self.state_dir.db().exists() {
            return;
        }
        let Ok(conn) = store::open(&self.state_dir.db()) else {
            return;
        };
        for record in prw_errors::Record::list(&conn, false).unwrap_or_default() {
            let gone = ReferenceSource::of(&record.source)
                .is_some_and(|source| !kept.iter().any(|(_, name)| name == source.name));
            if gone {
                prw_errors::Record::recovered(self.state_dir, &record.source);
            }
        }
    }

    pub(crate) fn one_at_a_time(&self) -> Option<fs::File> {
        let file = fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(false)
            .open(self.state_dir.join(format!("{STATE}.lock")))
            .ok()?;
        file.lock().ok()?;
        Some(file)
    }
}

fn is_not_a_repo(failed: &Failed) -> bool {
    matches!(
        failed,
        Failed::Said(words) if words.to_ascii_lowercase().contains("not a git repository")
    )
}

#[cfg(test)]
#[path = "tests/refs.rs"]
mod tests;
