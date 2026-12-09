use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::Error;
use prw_core::config::Settings;
use prw_core::githost::GitHost;
use prw_settings::github;
use prw_types::settings::Repo;
use serde_json::{json, Value};

const KEPT: Duration = Duration::from_secs(300);

pub struct Seen {
    pub repo: String,
    pub private: bool,
}

type Remembered = (Instant, Arc<Vec<Seen>>);
static REMEMBERED: Mutex<Option<HashMap<String, Remembered>>> = Mutex::new(None);

impl Seen {
    pub fn of_host(account: &dyn GitHost, host: &str) -> Result<Vec<Seen>, Error> {
        Ok(account
            .visible(host)?
            .into_iter()
            .map(|one| Seen {
                repo: one.repo,
                private: one.private,
            })
            .collect())
    }

    pub fn kept(host: &str, account: &dyn GitHost) -> Result<Arc<Vec<Seen>>, Error> {
        let held = || {
            REMEMBERED
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
        };
        if let Some((at, list)) = held().get_or_insert_with(HashMap::new).get(host) {
            if at.elapsed() < KEPT {
                return Ok(Arc::clone(list));
            }
        }
        let list = Arc::new(Seen::of_host(account, host)?);
        held().get_or_insert_with(HashMap::new).insert(
            host.to_string(),
            (prw_types::clock::begin(), Arc::clone(&list)),
        );
        Ok(list)
    }

    pub fn answer(list: &[Seen], raw: &Value) -> Value {
        let watched = Settings::from(raw.clone()).watched();
        let host = raw["github_host"].as_str().unwrap_or("");
        list.iter()
            .map(|one| {
                let slug = one.repo.to_lowercase();
                let kept = watched
                    .iter()
                    .find(|repo| repo.repo.to_string().to_lowercase() == slug);
                let folder = kept
                    .cloned()
                    .or_else(|| Some(Repo::at(host, one.repo.parse().ok()?)))
                    .and_then(|repo| repo.your_folder());
                json!({
                    "repo": one.repo,
                    "private": one.private,
                    "watched": kept.is_some(),
                    "folder": folder.map_or(String::new(), |path| path.display().to_string()),
                })
            })
            .collect()
    }
}

pub fn unreadable(account: Result<&dyn GitHost, &str>, host: &str, repo: &str) -> Option<String> {
    github::readable(account, host, repo)
}

pub fn login(account: Result<&dyn GitHost, &str>, host: &str) -> Result<String, Error> {
    Ok(github::login_of(account, host)?)
}

#[cfg(test)]
#[path = "tests/repos.rs"]
mod tests;
