use std::collections::BTreeMap;

use prw_core::account::Account;
use prw_core::github::Unread;
use prw_core::process::STOPPED;
use prw_core::reach::Reach;
use serde_json::{json, Value};

use crate::github::{Asked, SILENT, UNCHECKED};
use crate::Error;

pub struct GithubChecks<'a> {
    account: Result<&'a dyn Account, &'a Unread>,
}

impl<'a> GithubChecks<'a> {
    pub fn of(account: Result<&'a dyn Account, &'a Unread>) -> Self {
        Self { account }
    }

    fn login_asked(&self, host: &str) -> Result<String, Unread> {
        self.account
            .map_err(Unread::clone)
            .and_then(|account| account.login(host))
    }

    fn read_asked(&self, host: &str, repo: &str) -> Option<Unread> {
        match self.account {
            Ok(account) => account.unreadable(host, repo),
            Err(unread) => Some(unread.clone()),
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

    pub fn readable(&self, host: &str, repo: &str) -> Option<String> {
        self.read_asked(host, repo).map(|unread| unread.why)
    }

    pub fn checks(&self, clean: &Value) -> Asked {
        let default_host = clean["github_host"]
            .as_str()
            .unwrap_or("github.com")
            .to_string();
        let repos: Vec<(String, String, String)> = clean["repos"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|repo| {
                let own = |key: &str| repo[key].as_str().filter(|text| !text.is_empty());
                (
                    own("host").unwrap_or(&default_host).to_string(),
                    own("repo").unwrap_or("").to_string(),
                    own("me").or(clean["me"].as_str()).unwrap_or("").to_string(),
                )
            })
            .collect();
        let mut wanted: BTreeMap<(String, String), String> = BTreeMap::new();
        for (index, (host, _, login)) in repos.iter().enumerate() {
            let field = if *host == default_host && clean["me"].as_str() == Some(login) {
                "me".to_string()
            } else {
                format!("repos.{index}")
            };
            wanted.entry((host.clone(), login.clone())).or_insert(field);
        }
        let (logins, reads) = std::thread::scope(|scope| {
            let mut hosts: Vec<&String> = wanted.keys().map(|(host, _)| host).collect();
            hosts.dedup();
            let logins: Vec<_> = hosts
                .iter()
                .map(|host| ((*host).clone(), scope.spawn(|| self.login_asked(host))))
                .collect();
            let reads: Vec<_> = repos
                .iter()
                .map(|(host, repo, _)| scope.spawn(|| self.read_asked(host, repo)))
                .collect();
            (
                logins
                    .into_iter()
                    .map(|(host, handle)| (host, handle.join().ok()))
                    .collect::<BTreeMap<_, _>>(),
                reads
                    .into_iter()
                    .map(|handle| handle.join().ok())
                    .collect::<Vec<_>>(),
            )
        });
        let mut asked = Asked::default();
        for ((host, login), field) in &wanted {
            match logins.get(host).cloned().flatten() {
                Some(Err(unread)) if Self::silent(&unread) => {
                    asked.notes.insert(host.clone(), json!(SILENT));
                }
                Some(Err(_)) | None => {
                    asked.errors.insert(
                        field.clone(),
                        json!(format!(
                            "gh is not logged in to {host}: gh auth login --hostname {host}"
                        )),
                    );
                }
                Some(Ok(found)) if found != *login => {
                    asked.errors.insert(
                        field.clone(),
                        json!(format!("gh is logged in as {found}, not {login}")),
                    );
                }
                Some(Ok(_)) => {}
            }
        }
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
                        .or_insert(json!(format!("not readable with gh: {}", unread.why)));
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
