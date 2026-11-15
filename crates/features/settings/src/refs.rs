//! The reference repos (`reference_repos`: local folders, git or a docs folder with no git): which they are, what the
//! last syncs recorded in `<state folder>/refs.json`, and their fetch. A fetch moves only origin/<default branch>, never the
//! work tree, the index, HEAD, a local branch, another remote branch, a tag or FETCH_HEAD: the folders have your work.
use prw_core::statedir::StateDir;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{json, Map, Value};

use prw_core::store;

use crate::file::ConfigFile;
use crate::refdocs::RefDocs;
use crate::refsync::RefSync;
use crate::Error;

pub use crate::refsread::Reads;
pub use crate::refsync::{label, line};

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
        match RefSync::of(path).git(&["rev-parse", "--show-prefix"]) {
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
            Kind::Docs => RefDocs::of(folder).file_hash(path),
        }
    }
}

/// The reference repos of one state folder.
pub struct RefRepos<'a> {
    state_dir: &'a StateDir,
}

impl<'a> RefRepos<'a> {
    const SOURCE: &'static str = "reference repos:";

    pub fn of(state_dir: &'a StateDir) -> Self {
        Self { state_dir }
    }

    /// One repo as the last sync left it.
    pub(crate) fn blank(path: &str, name: &str) -> Value {
        json!({"name": name, "path": path, "branch": null, "sha": null, "web": null, "fetchedAt": null, "error": null, "failedAt": null})
    }

    /// (folder, its name), each configured folder once; the name is its last part, or as many parts as tell it from the
    /// others.
    pub fn folders(&self) -> Vec<(String, String)> {
        let raw = ConfigFile::of(self.state_dir)
            .read_raw()
            .ok()
            .flatten()
            .unwrap_or_default();
        let (mut paths, mut real): (Vec<String>, Vec<PathBuf>) = (Vec::new(), Vec::new());
        for path in raw["reference_repos"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            let folder = ConfigFile::expand(path);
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

    pub(crate) fn saved(&self) -> Map<String, Value> {
        fs::read_to_string(self.state_dir.join(STATE))
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    /// One record per configured repo, as the last sync left it. Reads no git and no network.
    pub fn status(&self) -> Vec<Value> {
        let known = self.saved();
        self.folders()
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

    /// The folder and name of a configured repo, by its name or its path.
    pub fn find(&self, key: &str) -> Result<(String, String), Error> {
        let repos = self.folders();
        let typed = ConfigFile::expand(key)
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

    /// The Errors panel hears of a failed fetch, and of its end: a failure is a warning while the last good fetch can be
    /// read, an error when there is none.
    pub(crate) fn told(&self, record: &Value) {
        let source = Self::source(record["name"].as_str().unwrap_or_default());
        let name = record["name"].as_str().unwrap_or_default();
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
        error.fix_hint = Some(format!(
            "{meanwhile} Check the folder and its access to origin, then ⚙ Settings → Reference repos → Fetch now."
        ));
        error.recovers = true;
        error.send(self.state_dir);
    }

    fn source(name: &str) -> String {
        format!("{}{name}", Self::SOURCE)
    }

    /// A reference repo taken out of the settings fails no more: its record closes.
    pub(crate) fn close_removed(&self, kept: &[(String, String)]) {
        let Ok(conn) = store::open(&self.state_dir.db()) else {
            return;
        };
        for record in prw_errors::Record::list(&conn, false).unwrap_or_default() {
            let gone = record.source.starts_with(Self::SOURCE)
                && !kept
                    .iter()
                    .any(|(_, name)| Self::source(name) == record.source);
            if gone {
                prw_errors::Record::recovered(self.state_dir, &record.source);
            }
        }
    }

    /// The sync's lock, held until it is dropped; none when the lock file cannot be made (the sync goes on without).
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

    /// Fetches every reference repo, records the results in refs.json and returns them (as `status` does).
    pub fn sync(&self) -> Vec<Value> {
        let repos = self.folders();
        self.close_removed(&repos);
        if repos.is_empty() {
            return Vec::new();
        }
        // one sync at a time: a review pass and Fetch now wait for each other
        let _alone = self.one_at_a_time();
        let mut known = self.saved();
        let records: Vec<Value> = repos
            .iter()
            .map(|(path, name)| {
                RefSync::of(path).sync_one(name, known.get(path).unwrap_or(&Value::Null))
            })
            .collect();
        for record in &records {
            self.told(record);
            known.insert(
                record["path"].as_str().unwrap_or("").to_string(),
                record.clone(),
            );
        }
        let temp = self.state_dir.join(format!("{STATE}.tmp"));
        let _ = fs::write(
            &temp,
            serde_json::to_string_pretty(&Value::Object(known)).unwrap_or_default(),
        )
        .and_then(|()| fs::rename(&temp, self.state_dir.join(STATE)));
        records
    }

    /// POST /api/refs/fetch: Fetch now. `{ok, message (for the toast), repos}`.
    pub fn fetch_now(&self) -> Value {
        let records = self.sync();
        let failed: Vec<String> = records
            .iter()
            .filter(|r| !r["error"].is_null())
            .map(|r| {
                format!(
                    "{}: {}",
                    r["name"].as_str().unwrap_or(""),
                    r["error"].as_str().unwrap_or("")
                )
            })
            .collect();
        let message = if failed.is_empty() {
            format!(
                "fetched {} reference repo{}",
                records.len(),
                if records.len() == 1 { "" } else { "s" }
            )
        } else {
            failed.join("; ").chars().take(300).collect()
        };
        json!({"ok": failed.is_empty(), "message": message, "repos": records})
    }

    /// The commit a read uses: the last sync's, else what origin/<default branch> has here now.
    pub fn commit_read(&self, path: &str, name: &str) -> Result<(Value, String), Error> {
        let mut record = self
            .status()
            .into_iter()
            .find(|r| r["path"] == json!(path))
            .unwrap_or_else(|| Self::blank(path, name));
        let kind = Kind::at(path).map_err(|why| Error::Refused(format!("{name}: {why}")))?;
        record["kind"] = json!(kind.word());
        if kind == Kind::Docs {
            return Ok((record, String::new()));
        }
        if let Some(sha) = record["sha"].as_str().filter(|sha| {
            RefSync::of(path)
                .git(&["cat-file", "-e", &format!("{sha}^{{commit}}")])
                .is_ok()
        }) {
            return Ok((record.clone(), sha.to_string()));
        }
        let branch = RefSync::of(path)
            .default_branch(record["branch"].as_str())
            .map_err(|_| {
                Error::Refused(format!(
                    "{name}: nothing fetched here yet; run prw read refs sync"
                ))
            })?;
        record["branch"] = json!(branch);
        let sha = RefSync::of(path).tip(&branch)?;
        Ok((record, sha))
    }

    /// Of `paths`, those the repo's commit read (the last sync's) changed since `since`. A `since` the folder does not
    /// have (a force-push on its main) counts every path as changed.
    pub fn changed(&self, name: &str, since: &str, paths: &[String]) -> Vec<String> {
        let Ok((folder, _)) = self.find(name) else {
            return Vec::new();
        };
        let record = self.saved().get(&folder).cloned().unwrap_or_default();
        if Kind::of(&record) == Kind::Docs {
            return paths
                .iter()
                .filter(|one| RefDocs::of(&folder).file_hash(one) != since)
                .cloned()
                .collect();
        }
        let Some(commit) = record["sha"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(String::from)
        else {
            return Vec::new();
        };
        if RefSync::of(&folder)
            .git(&["cat-file", "-e", &format!("{since}^{{commit}}")])
            .is_err()
        {
            return paths.to_vec();
        }
        let Ok(out) = RefSync::of(&folder).git(&["diff", "--name-only", "-z", since, &commit])
        else {
            return Vec::new();
        };
        let listed: Vec<&str> = out.split('\0').filter(|s| !s.is_empty()).collect();
        paths
            .iter()
            .filter(|one| listed.contains(&one.as_str()))
            .cloned()
            .collect()
    }
}
