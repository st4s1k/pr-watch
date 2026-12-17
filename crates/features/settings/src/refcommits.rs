use std::collections::HashMap;
use std::fs;
use std::path::Path;

use prw_core::config::Settings;
use prw_core::git::Git;
use prw_core::log::OrLog;
use prw_core::ticketboard::TicketBoard;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::refdocs::RefDocs;
use crate::refs::{Kind, RefRepos, STATE};
use crate::refsync::RefSync;
use crate::Error;

pub struct RefCommits<'a> {
    state_dir: &'a StateDir,
    repos: RefRepos<'a>,
    git: Option<&'a dyn Git>,
    board: Option<&'a dyn TicketBoard>,
    known_tips: Option<&'a HashMap<String, String>>,
}

impl<'a> RefCommits<'a> {
    pub fn of(state_dir: &'a StateDir, git: Option<&'a dyn Git>) -> Self {
        Self {
            state_dir,
            repos: RefRepos::of(state_dir),
            git,
            board: None,
            known_tips: None,
        }
    }

    #[must_use]
    pub fn with_board(mut self, board: Option<&'a dyn TicketBoard>) -> Self {
        self.board = board;
        self
    }

    #[must_use]
    pub fn with_known_tips(mut self, tips: &'a HashMap<String, String>) -> Self {
        self.known_tips = Some(tips);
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
            .map(|board| board.site().trim().trim_end_matches('/').to_string())
            .unwrap_or_default()
    }

    pub fn sync(&self) -> Vec<Value> {
        let repos = self.repos.folders();
        self.repos.close_removed(&repos);
        if repos.is_empty() {
            return Vec::new();
        }
        let _alone = self.repos.one_at_a_time();
        let mut known = self.repos.saved();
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
                                self.board,
                            );
                            if let Some(tips) = self.known_tips {
                                sync = sync.with_known_tips(tips);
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
        for record in &records {
            self.repos.told(record);
            known.insert(
                record["path"].as_str().unwrap_or("").to_string(),
                record.clone(),
            );
        }
        let temp = self.state_dir.join(format!("{STATE}.tmp"));
        fs::write(
            &temp,
            serde_json::to_string_pretty(&Value::Object(known)).unwrap_or_default(),
        )
        .and_then(|()| fs::rename(&temp, self.state_dir.join(STATE)))
        .or_log("reference commits");
        records
    }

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

    pub fn changed(&self, name: &str, since: &str, paths: &[String]) -> Vec<String> {
        let Ok((folder, _)) = self.repos.find(name) else {
            return Vec::new();
        };
        let record = self.repos.saved().get(&folder).cloned().unwrap_or_default();
        if Kind::of(&record) == Kind::Docs {
            return paths
                .iter()
                .filter(|one| RefDocs::of(&folder).file_hash(one) != since)
                .cloned()
                .collect();
        }
        if Kind::of(&record) == Kind::Confluence {
            let current = record["sha"].as_str().unwrap_or("");
            return if !current.is_empty() && current != since {
                paths.to_vec()
            } else {
                Vec::new()
            };
        }
        let Some(commit) = record["sha"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(String::from)
        else {
            return Vec::new();
        };
        let Some(git) = self.git else {
            return paths.to_vec();
        };
        let dir = Path::new(&folder);
        if !since.parse().is_ok_and(|sha| git.has_commit(dir, &sha)) {
            return paths.to_vec();
        }
        let Ok(listed) = git.changed(dir, since, &commit) else {
            return Vec::new();
        };
        paths
            .iter()
            .filter(|one| listed.contains(one))
            .cloned()
            .collect()
    }
}

#[cfg(test)]
#[path = "tests/refcommits.rs"]
mod tests;
