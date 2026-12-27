use std::collections::{BTreeMap, BTreeSet};

use prw_core::githost::GitHost;
use prw_core::githost::Unread;
use prw_core::process::STOPPED;
use prw_core::reach::Reach;
use prw_core::HostError;
use prw_types::reposlug::RepoSlug;
use serde_json::{json, Value};

use crate::github::{Asked, SILENT, UNCHECKED};
use crate::Error;

pub struct GithubChecks<'a> {
    account: Result<&'a dyn GitHost, Unread>,
}

impl<'a> GithubChecks<'a> {
    pub fn of(account: Result<&'a dyn GitHost, &str>) -> Self {
        Self {
            account: account.map_err(|why| Unread {
                why: why.to_string(),
                reach: Reach::Turned,
            }),
        }
    }

    fn login_asked(&self, host: &str) -> Result<String, Unread> {
        self.account
            .clone()
            .and_then(|account| account.login(host).map(|login| login.to_string()))
    }

    fn token_login_asked(&self, host: &str) -> Result<Option<String>, Unread> {
        let account = self.account.clone()?;
        account
            .quick_login(host)
            .map(|login| login.map(|login| login.to_string()))
            .map_err(|failed| Unread {
                reach: failed.reach(),
                why: HostError::from_failed(failed).to_string(),
            })
    }

    fn read_asked(&self, host: &str, repo: &str) -> Option<Unread> {
        let account = match &self.account {
            Ok(account) => *account,
            Err(unread) => return Some(unread.clone()),
        };
        match repo.parse::<RepoSlug>() {
            Ok(slug) => account.unreadable(host, &slug),
            Err(why) => Some(Unread {
                reach: Reach::Answered,
                why: why.to_string(),
            }),
        }
    }

    pub(crate) fn silent(unread: &Unread) -> bool {
        matches!(unread.reach, Reach::Lost | Reach::Offline) && !unread.why.contains(STOPPED)
    }

    pub fn login_of(&self, host: &str) -> Result<String, Error> {
        self.login_asked(host).map_err(|unread| {
            Error::Refused(if Self::silent(&unread) {
                SILENT.into()
            } else {
                unread.why
            })
        })
    }

    pub fn token_login_of(&self, host: &str) -> Result<Option<String>, Error> {
        self.token_login_asked(host).map_err(|unread| {
            Error::Refused(if Self::silent(&unread) {
                SILENT.into()
            } else {
                unread.why
            })
        })
    }

    fn ask_logins(
        &self,
        hosts: &[String],
    ) -> BTreeMap<String, Option<Result<Option<String>, Unread>>> {
        std::thread::scope(|scope| {
            let logins: Vec<_> = hosts
                .iter()
                .map(|host| (host.clone(), scope.spawn(|| self.token_login_asked(host))))
                .collect();
            logins
                .into_iter()
                .map(|(host, handle)| (host, handle.join().ok()))
                .collect()
        })
    }

    pub fn checks(&self, clean: &Value) -> Asked {
        let repos: Vec<(String, String, Option<String>)> = clean["repos"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|repo| {
                let own = |key: &str| repo[key].as_str().filter(|text| !text.is_empty());
                (
                    own("host").unwrap_or("github.com").to_string(),
                    own("repo").unwrap_or("").to_string(),
                    own("me").map(str::to_string),
                )
            })
            .collect();
        let mut hosts: Vec<String> = repos.iter().map(|(host, _, _)| host.clone()).collect();
        if hosts.is_empty() {
            hosts.push("github.com".into());
        }
        hosts.sort();
        hosts.dedup();
        let logins = self.ask_logins(&hosts);
        let mut asked = Asked::default();
        let mut unsigned_in = BTreeSet::new();
        for host in &hosts {
            match logins.get(host).cloned().flatten() {
                Some(Err(unread)) if Self::silent(&unread) => {
                    asked.notes.insert(host.clone(), json!(SILENT));
                }
                Some(Err(unread)) => {
                    asked
                        .errors
                        .insert(format!("host:{host}"), json!(unread.why));
                }
                Some(Ok(None)) | None => {
                    unsigned_in.insert(host.clone());
                    asked.notes.insert(
                        host.clone(),
                        json!(format!(
                            "GitHub is not signed in on {host}: paste a token in Settings › Accounts"
                        )),
                    );
                }
                Some(Ok(Some(found))) => {
                    for (index, (r_host, _, explicit_me)) in repos.iter().enumerate() {
                        if r_host == host {
                            if let Some(expected) = explicit_me {
                                if found != *expected {
                                    asked.errors.insert(
                                        format!("repos.{index}"),
                                        json!(format!(
                                            "GitHub is signed in as {found}, not {expected}"
                                        )),
                                    );
                                }
                            }
                        }
                    }
                }
            }
        }
        let reads = std::thread::scope(|scope| {
            let reads: Vec<_> = repos
                .iter()
                .map(|(host, repo, _)| {
                    (!unsigned_in.contains(host))
                        .then(|| scope.spawn(|| self.read_asked(host, repo)))
                })
                .collect();
            reads
                .into_iter()
                .map(|handle| handle.and_then(|handle| handle.join().ok()))
                .collect::<Vec<_>>()
        });
        for (index, read) in reads.into_iter().enumerate() {
            match read {
                Some(Some(unread)) if Self::silent(&unread) => {
                    asked
                        .notes
                        .insert(format!("repos.{index}"), json!(UNCHECKED));
                    asked.notes.insert(repos[index].0.clone(), json!(SILENT));
                }
                Some(Some(unread)) => {
                    asked
                        .errors
                        .entry(format!("repos.{index}"))
                        .or_insert(json!(format!("not readable on GitHub: {}", unread.why)));
                }
                _ => {}
            }
        }
        asked
    }
}

#[cfg(test)]
#[path = "tests/githubchecks.rs"]
mod tests;
