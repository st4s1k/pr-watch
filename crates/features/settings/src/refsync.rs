use std::collections::{HashMap, HashSet};
use std::path::Path;

use prw_core::git::{said, Git};
use prw_core::ticketboard::TicketBoard;
use prw_core::GitError;
use prw_types::clock;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::refconfluence::RefConfluence;
use crate::refdocs::RefDocs;
use crate::refs::{Kind, RefRepos};
use crate::refsread::RefRead;
use crate::Error;

pub(crate) struct RefSync<'a> {
    path: &'a str,
    git: Option<&'a dyn Git>,
    state_dir: Option<&'a StateDir>,
    jira_site: String,
    board: Option<&'a dyn TicketBoard>,
    known_tips: Option<&'a HashMap<String, String>>,
    unread_urls: Option<&'a HashSet<String>>,
}

struct OriginHead {
    branch: String,
    tip: Option<String>,
}

struct Fetched {
    sha: String,
    branch: String,
    web: Option<String>,
    remote_url: Option<String>,
}

enum FetchOutcome {
    Updated(Fetched),
    Unread,
}

impl<'a> RefSync<'a> {
    pub(crate) fn of(path: &'a str, git: Option<&'a dyn Git>) -> Self {
        Self {
            path,
            git,
            state_dir: None,
            jira_site: String::new(),
            board: None,
            known_tips: None,
            unread_urls: None,
        }
    }

    pub(crate) fn with_known_tips(mut self, tips: &'a HashMap<String, String>) -> Self {
        self.known_tips = Some(tips);
        self
    }

    pub(crate) fn with_unread_urls(mut self, unread: &'a HashSet<String>) -> Self {
        self.unread_urls = Some(unread);
        self
    }

    fn remote_key(url: &str) -> Option<String> {
        RefRead::web_url(url).map(|web| web.to_ascii_lowercase())
    }

    pub(crate) fn with_confluence(
        mut self,
        state_dir: &'a StateDir,
        jira_site: String,
        board: Option<&'a dyn TicketBoard>,
    ) -> Self {
        self.state_dir = Some(state_dir);
        self.jira_site = jira_site;
        self.board = board;
        self
    }

    fn git(&self) -> Result<&'a dyn Git, Error> {
        self.git.ok_or_else(|| Error::CoreGit(GitError::NoGit))
    }

    fn origins_default(listed: &str) -> Result<OriginHead, Error> {
        let (mut head, mut head_tip, mut refs) = (None, None, Vec::new());
        for row in listed.lines() {
            let (value, name) = row.split_once('\t').unwrap_or((row, ""));
            if name == "HEAD" {
                if let Some(branch) = value.strip_prefix("ref: refs/heads/") {
                    head = Some(branch.to_string());
                } else if !value.is_empty() {
                    head_tip = Some(value.to_string());
                }
            }
            refs.push((name.to_string(), value.to_string()));
        }
        let branch = head
            .or_else(|| {
                ["main", "master"]
                    .iter()
                    .find(|b| {
                        refs.iter()
                            .any(|(name, _)| name == &format!("refs/heads/{b}"))
                    })
                    .map(std::string::ToString::to_string)
            })
            .ok_or_else(|| {
                Error::from("default branch unknown: origin has no HEAD, main or master")
            })?;
        let target = format!("refs/heads/{branch}");
        let tip = refs
            .into_iter()
            .find(|(name, value)| name == &target && !value.is_empty())
            .map(|(_, value)| value)
            .or(head_tip);
        Ok(OriginHead { branch, tip })
    }

    pub(crate) fn default_branch(&self, recorded: Option<&str>) -> Result<String, Error> {
        let Some(git) = self.git else {
            return Err("origin has no main or master branch here".into());
        };
        let dir = Path::new(self.path);
        let head = git.default_branch(dir);
        recorded
            .map(String::from)
            .into_iter()
            .chain([head, "main".into(), "master".into()])
            .find(|branch| {
                git.resolve(dir, &format!("refs/remotes/origin/{branch}"))
                    .is_some()
            })
            .ok_or_else(|| Error::from("origin has no main or master branch here"))
    }

    pub(crate) fn tip(&self, branch: &str) -> Result<String, Error> {
        let git = self.git()?;
        git.resolve(
            Path::new(self.path),
            &format!("refs/remotes/origin/{branch}^{{commit}}"),
        )
        .map(|sha| sha.to_string())
        .ok_or_else(|| Error::Git(format!("origin/{branch} names no commit here")))
    }

    fn fetched(&self, name: &str) -> Result<FetchOutcome, Error> {
        let git = self.git()?;
        let dir = Path::new(self.path);
        let mut remote_loaded: Option<Option<String>> = None;
        if self.known_tips.is_some() || self.unread_urls.is_some() {
            let url = git.remote_url(dir);
            let key = url.as_deref().and_then(Self::remote_key);
            if self
                .unread_urls
                .is_some_and(|unread| key.as_deref().is_some_and(|k| unread.contains(k)))
            {
                return Ok(FetchOutcome::Unread);
            }
            if let Some(tips) = self.known_tips {
                let known = key
                    .as_deref()
                    .and_then(|k| tips.get(k))
                    .or_else(|| tips.get(&name.to_ascii_lowercase()));
                if let Some(remote_sha) = known {
                    if let Ok(branch) = self.default_branch(None) {
                        let tip = if self.tip(&branch).ok().as_deref() == Some(remote_sha.as_str())
                        {
                            Some(remote_sha.clone())
                        } else if git.fetch_ref(dir, &branch).is_ok() {
                            Some(self.tip(&branch)?)
                        } else {
                            None
                        };
                        if let Some(sha) = tip {
                            let web = url.as_deref().and_then(RefRead::github_web_url);
                            return Ok(FetchOutcome::Updated(Fetched {
                                sha,
                                branch,
                                web,
                                remote_url: url,
                            }));
                        }
                    }
                }
            }
            remote_loaded = Some(url);
        }
        let listed = git
            .origin_symrefs(dir)
            .map_err(|why| Error::Refused(format!("fetch failed: {}", said(why))))?;
        let origin = Self::origins_default(&listed)?;
        let tip = match origin.tip {
            Some(ref remote)
                if self.tip(&origin.branch).ok().as_deref() == Some(remote.as_str()) =>
            {
                remote.clone()
            }
            _ => {
                git.fetch_ref(dir, &origin.branch)
                    .map_err(|why| Error::Refused(format!("fetch failed: {}", said(why))))?;
                self.tip(&origin.branch)?
            }
        };
        let remote = remote_loaded.unwrap_or_else(|| git.remote_url(dir));
        let web = remote.as_deref().and_then(RefRead::github_web_url);
        Ok(FetchOutcome::Updated(Fetched {
            sha: tip,
            branch: origin.branch,
            web,
            remote_url: remote,
        }))
    }

    fn fast_git(&self, name: &str, before: &Value, now: &str) -> Option<Value> {
        if before["kind"] != Kind::Git.word() || !Path::new(self.path).join(".git").exists() {
            return None;
        }
        let key = before["remoteUrl"].as_str().and_then(Self::remote_key)?;
        if self.unread_urls.is_some_and(|unread| unread.contains(&key)) {
            let mut record = before.clone();
            record["name"] = json!(name);
            record["path"] = json!(self.path);
            return Some(record);
        }
        if !before["error"].is_null() {
            return None;
        }
        let kept_sha = before["sha"].as_str().filter(|s| !s.is_empty())?;
        let matches = self
            .known_tips
            .and_then(|tips| tips.get(&key))
            .is_some_and(|tip| tip == kept_sha);
        if !matches {
            return None;
        }
        let mut record = before.clone();
        record["name"] = json!(name);
        record["path"] = json!(self.path);
        record["fetchedAt"] = json!(now);
        Some(record)
    }

    pub(crate) fn sync_one(&self, name: &str, before: &Value) -> Value {
        let _part = tracing::info_span!(
            target: "spans",
            "check.part",
            step = "act",
            part = "ref_sync",
            repo = name
        )
        .entered();
        let path = self.path;
        let now = clock::stamp(clock::now());
        if let Some(record) = self.fast_git(name, before, &now) {
            return record;
        }
        let mut record = RefRepos::blank(path, name);
        let kind = match Kind::at(path, self.git) {
            Ok(kind) => kind,
            Err(why) => {
                failed(&mut record, &why.to_string(), &now);
                return record;
            }
        };
        for (key, value) in before.as_object().into_iter().flatten() {
            record[key.as_str()] = value.clone();
        }
        record["kind"] = json!(kind.word());
        match kind {
            Kind::Docs => match RefDocs::of(path).hash() {
                Ok(sha) => recorded(&mut record, &sha, None, None, &now),
                Err(why) => failed(&mut record, &why.to_string(), &now),
            },
            Kind::Confluence => match RefConfluence::fetch(path, &self.jira_site, self.board) {
                Ok(page) => {
                    let saved = self.state_dir.map_or(Ok(()), |dir| {
                        RefConfluence::of(dir).save_text(&page.id, &page.text)
                    });
                    match saved {
                        Ok(()) => {
                            record["name"] = json!(page.title);
                            record["title"] = json!(page.title);
                            record["date"] = json!(page.updated);
                            record["pageId"] = json!(page.id);
                            recorded(
                                &mut record,
                                &page.version.to_string(),
                                None,
                                Some(path),
                                &now,
                            );
                        }
                        Err(why) => failed(&mut record, &why.to_string(), &now),
                    }
                }
                Err(why) => failed(&mut record, &why.to_string(), &now),
            },
            Kind::Git => match self.fetched(name) {
                Ok(FetchOutcome::Unread) => {}
                Ok(FetchOutcome::Updated(fetched)) => {
                    if let Some(url) = fetched.remote_url {
                        record["remoteUrl"] = json!(url);
                    }
                    recorded(
                        &mut record,
                        &fetched.sha,
                        Some(&fetched.branch),
                        fetched.web.as_deref(),
                        &now,
                    );
                }
                Err(why) => {
                    failed(&mut record, &why.to_string(), &now);
                    if record["sha"].is_null() {
                        if let Ok(branch) = self.default_branch(None) {
                            if let Ok(sha) = self.tip(&branch) {
                                record["branch"] = json!(branch);
                                record["sha"] = json!(sha);
                            }
                        }
                    }
                }
            },
        }
        record
    }
}

fn failed(record: &mut Value, why: &str, now: &str) {
    record["error"] = json!(why.chars().take(200).collect::<String>());
    record["failedAt"] = json!(now);
}

fn recorded(record: &mut Value, sha: &str, branch: Option<&str>, web: Option<&str>, now: &str) {
    record.as_object_mut().into_iter().for_each(|map| {
        map.extend([
            ("branch".into(), json!(branch)),
            ("sha".into(), json!(sha)),
            ("web".into(), json!(web)),
            ("fetchedAt".into(), json!(now)),
            ("error".into(), Value::Null),
            ("failedAt".into(), Value::Null),
        ]);
    });
}

pub fn label(record: &Value) -> Option<String> {
    let sha = record["sha"].as_str()?;
    let short = &sha[..7.min(sha.len())];
    Some(match Kind::of(record) {
        Kind::Git => format!("{} at {short}", record["branch"].as_str().unwrap_or("")),
        Kind::Docs => format!("{} {short}", Kind::Docs.word()),
        Kind::Confluence => match record["date"].as_str().filter(|date| !date.is_empty()) {
            Some(date) => format!("page version {sha} of {date}"),
            None => format!("page version {sha}"),
        },
    })
}

pub fn line(record: &Value, now: i64) -> String {
    let at = label(record);
    if let Some(error) = record["error"].as_str() {
        return at.map_or_else(|| error.to_string(), |at| format!("{error} · reading {at}"));
    }
    match record["fetchedAt"].as_str().and_then(clock::parse) {
        None => "not fetched yet".into(),
        Some(then) => format!(
            "fetched {} · {}",
            ago((now - then).max(0)),
            at.unwrap_or_default()
        ),
    }
}

fn ago(seconds: i64) -> String {
    match seconds {
        0..=9 => "just now".into(),
        10..=59 => format!("{seconds} s ago"),
        60..=3599 => format!("{} min ago", seconds / 60),
        3600..=86399 => format!("{} h ago", seconds / 3600),
        _ => format!("{} d ago", seconds / 86400),
    }
}

#[cfg(test)]
#[path = "tests/refsync.rs"]
mod tests;
