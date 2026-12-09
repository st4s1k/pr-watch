use std::fs;
use std::path::Path;

use prw_core::git::Git;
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
}

impl<'a> RefCommits<'a> {
    pub fn of(state_dir: &'a StateDir, git: Option<&'a dyn Git>) -> Self {
        Self {
            state_dir,
            repos: RefRepos::of(state_dir),
            git,
        }
    }

    pub fn sync(&self) -> Vec<Value> {
        let repos = self.repos.folders();
        self.repos.close_removed(&repos);
        if repos.is_empty() {
            return Vec::new();
        }
        let _alone = self.repos.one_at_a_time();
        let mut known = self.repos.saved();
        let records: Vec<Value> = repos
            .iter()
            .map(|(path, name)| {
                RefSync::of(path, self.git).sync_one(name, known.get(path).unwrap_or(&Value::Null))
            })
            .collect();
        for record in &records {
            self.repos.told(record);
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
