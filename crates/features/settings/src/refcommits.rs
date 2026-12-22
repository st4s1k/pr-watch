use std::collections::{HashMap, HashSet};
use std::path::Path;

use prw_core::config::Settings;
use prw_core::git::Git;
use prw_core::log::OrLog;
use prw_core::ticketboard::signedout::SignedOut;
use prw_core::ticketboard::TicketBoard;
use prw_types::statedir::StateDir;
use serde_json::{json, Map, Value};

use crate::file::ConfigFile;
use crate::refdocs::RefDocs;
use crate::refs::{Kind, RefRepos, STATE};
use crate::refsync::RefSync;
use crate::Error;

pub struct RefLookup {
    folders: Vec<(String, String)>,
    saved: Map<String, Value>,
}

impl RefLookup {
    fn find(&self, key: &str) -> Option<&str> {
        let typed = if prw_core::jira::confluence::is_url(key) {
            key.trim().trim_end_matches('/').to_string()
        } else {
            ConfigFile::expand(key)
                .to_string_lossy()
                .trim_end_matches('/')
                .to_string()
        };
        self.folders
            .iter()
            .find(|(path, name)| key == name || typed == *path)
            .map(|(path, _)| path.as_str())
    }
}

pub enum RefDiff {
    None,
    All,
    Files(HashSet<String>),
    Docs { folder: String, since: String },
}

impl RefDiff {
    pub fn matching(&self, paths: &[String]) -> Vec<String> {
        match self {
            Self::None => Vec::new(),
            Self::All => paths.to_vec(),
            Self::Files(listed) => paths
                .iter()
                .filter(|one| listed.contains(one.as_str()))
                .cloned()
                .collect(),
            Self::Docs { folder, since } => paths
                .iter()
                .filter(|one| RefDocs::of(folder).file_hash(one) != *since)
                .cloned()
                .collect(),
        }
    }

    pub fn any_matching(&self, paths: &[String]) -> bool {
        match self {
            Self::None => false,
            Self::All => !paths.is_empty(),
            Self::Files(listed) => paths.iter().any(|one| listed.contains(one.as_str())),
            Self::Docs { folder, since } => paths
                .iter()
                .any(|one| RefDocs::of(folder).file_hash(one) != *since),
        }
    }
}

pub struct RefCommits<'a> {
    state_dir: &'a StateDir,
    repos: RefRepos<'a>,
    git: Option<&'a dyn Git>,
    board: Result<&'a dyn TicketBoard, SignedOut>,
    known_tips: Option<&'a HashMap<String, String>>,
    unread_urls: Option<&'a HashSet<String>>,
}

impl<'a> RefCommits<'a> {
    pub fn of(state_dir: &'a StateDir, git: Option<&'a dyn Git>) -> Self {
        Self {
            state_dir,
            repos: RefRepos::of(state_dir),
            git,
            board: Err(SignedOut::NothingSaved),
            known_tips: None,
            unread_urls: None,
        }
    }

    #[must_use]
    pub fn with_board(mut self, board: Result<&'a dyn TicketBoard, SignedOut>) -> Self {
        self.board = board;
        self
    }

    #[must_use]
    pub fn with_known_tips(mut self, tips: &'a HashMap<String, String>) -> Self {
        self.known_tips = Some(tips);
        self
    }

    #[must_use]
    pub fn with_unread_urls(mut self, unread: &'a HashSet<String>) -> Self {
        self.unread_urls = Some(unread);
        self
    }

    fn jira_site(&self) -> String {
        let configured = Settings::of(self.state_dir)
            .setting("jira_site")
            .as_str()
            .unwrap_or("")
            .trim()
            .trim_end_matches('/')
            .to_string();
        if !configured.is_empty() {
            return configured;
        }
        self.board
            .as_ref()
            .map(|board| board.site().trim().trim_end_matches('/').to_string())
            .unwrap_or_default()
    }

    pub fn sync(&self) -> Result<Vec<Value>, Error> {
        let repos = self.repos.folders_read()?;
        self.repos.close_removed(&repos);
        if repos.is_empty() {
            return Ok(Vec::new());
        }
        let _alone = self.repos.one_at_a_time();
        let known = self.repos.saved();
        let jira_site = self.jira_site();
        let dispatch = tracing::dispatcher::get_default(Clone::clone);
        let records: Vec<Value> = std::thread::scope(|scope| {
            let handles: Vec<_> = repos
                .iter()
                .map(|(path, name)| {
                    let before = known.get(path).unwrap_or(&Value::Null);
                    let site = jira_site.as_str();
                    let dispatch = dispatch.clone();
                    scope.spawn(move || {
                        tracing::dispatcher::with_default(&dispatch, || {
                            let mut sync = RefSync::of(path, self.git).with_confluence(
                                self.state_dir,
                                site.to_string(),
                                self.board.clone(),
                            );
                            if let Some(tips) = self.known_tips {
                                sync = sync.with_known_tips(tips);
                            }
                            if let Some(unread) = self.unread_urls {
                                sync = sync.with_unread_urls(unread);
                            }
                            sync.sync_one(name, before)
                        })
                    })
                })
                .collect();
            handles
                .into_iter()
                .map(|handle| handle.join().unwrap_or(Value::Null))
                .collect()
        });
        self.keep(known, &records);
        Ok(records)
    }

    fn keep(&self, mut known: Map<String, Value>, records: &[Value]) {
        let mut updated = false;
        for record in records {
            let path = record["path"].as_str().unwrap_or("");
            let before = known.get(path);
            if record_changed(before, record) {
                self.repos.told(record);
            }
            if before != Some(record) {
                known.insert(path.to_string(), record.clone());
                updated = true;
            }
        }
        if updated {
            self.save(&known);
        }
    }

    fn save(&self, known: &Map<String, Value>) {
        prw_core::safefile::SafeFile::write(
            &self.state_dir.join(STATE),
            serde_json::to_string_pretty(known)
                .unwrap_or_default()
                .as_bytes(),
        )
        .or_log("reference commits");
    }

    pub fn sync_one(&self, path: &str, name: &str) -> Value {
        let _alone = self.repos.one_at_a_time();
        let known = self.repos.saved();
        let record = RefSync::of(path, self.git)
            .with_confluence(self.state_dir, self.jira_site(), self.board.clone())
            .sync_one(name, known.get(path).unwrap_or(&Value::Null));
        self.keep(known, std::slice::from_ref(&record));
        record
    }

    pub fn fetch_now(&self) -> Value {
        let records = match self.sync() {
            Ok(records) => records,
            Err(why) => return json!({"ok": false, "message": why.refusal(), "repos": []}),
        };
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

    pub fn commit_read(&self, path: &str, name: &str) -> Result<(Value, String), Error> {
        let mut record = self
            .repos
            .status()
            .into_iter()
            .find(|r| r["path"] == json!(path))
            .unwrap_or_else(|| RefRepos::blank(path, name));
        let kind =
            Kind::at(path, self.git).map_err(|why| Error::Refused(format!("{name}: {why}")))?;
        record["kind"] = json!(kind.word());
        if kind == Kind::Docs {
            return Ok((record, String::new()));
        }
        if kind == Kind::Confluence {
            let version = record["sha"]
                .as_str()
                .filter(|sha| !sha.is_empty())
                .ok_or_else(|| {
                    Error::Refused(format!(
                        "{name}: nothing fetched here yet; run ticket-workflow read refs sync"
                    ))
                })?
                .to_string();
            return Ok((record, version));
        }
        let dir = Path::new(path);
        if let Some(sha) = record["sha"].as_str().filter(|sha| {
            self.git
                .is_some_and(|git| sha.parse().is_ok_and(|sha| git.has_commit(dir, &sha)))
        }) {
            return Ok((record.clone(), sha.to_string()));
        }
        let branch = RefSync::of(path, self.git)
            .default_branch(record["branch"].as_str())
            .map_err(|_| {
                Error::Refused(format!(
                    "{name}: nothing fetched here yet; run ticket-workflow read refs sync"
                ))
            })?;
        record["branch"] = json!(branch);
        let sha = RefSync::of(path, self.git).tip(&branch)?;
        Ok((record, sha))
    }

    pub fn lookup(&self) -> RefLookup {
        let saved = self.repos.saved();
        let folders = self.repos.folders_with(&saved);
        RefLookup { folders, saved }
    }

    pub fn diff_in(&self, lookup: &RefLookup, name: &str, since: &str) -> RefDiff {
        let Some(folder) = lookup.find(name) else {
            return RefDiff::None;
        };
        let record = lookup.saved.get(folder).cloned().unwrap_or_default();
        if Kind::of(&record) == Kind::Docs {
            return RefDiff::Docs {
                folder: folder.to_string(),
                since: since.to_string(),
            };
        }
        if Kind::of(&record) == Kind::Confluence {
            let current = record["sha"].as_str().unwrap_or("");
            return if !current.is_empty() && current != since {
                RefDiff::All
            } else {
                RefDiff::None
            };
        }
        let Some(commit) = record["sha"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(String::from)
        else {
            return RefDiff::None;
        };
        let Some(git) = self.git else {
            return RefDiff::All;
        };
        let dir = Path::new(folder);
        if !since.parse().is_ok_and(|sha| git.has_commit(dir, &sha)) {
            return RefDiff::All;
        }
        match git.changed(dir, since, &commit) {
            Ok(listed) => RefDiff::Files(listed.into_iter().collect()),
            Err(why) => {
                prw_core::log::action(&format!("reference repo {name}: diff since {since} failed, every read file counts as changed: {why}"));
                RefDiff::All
            }
        }
    }

    pub fn changed(&self, name: &str, since: &str, paths: &[String]) -> Vec<String> {
        let lookup = self.lookup();
        self.diff_in(&lookup, name, since).matching(paths)
    }
}

fn record_changed(before: Option<&Value>, after: &Value) -> bool {
    before.is_none_or(|was| {
        was["sha"] != after["sha"]
            || was["error"] != after["error"]
            || was["branch"] != after["branch"]
            || was["remoteUrl"] != after["remoteUrl"]
            || was["kind"] != after["kind"]
            || was["title"] != after["title"]
            || was["date"] != after["date"]
            || was["pageId"] != after["pageId"]
    })
}

#[cfg(test)]
#[path = "tests/refcommits.rs"]
mod tests;
