use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use crate::githost::{GitHost, Unread};
use prw_types::clock;
use prw_types::gitlogin::GitLogin;
use prw_types::settings::Repo;

struct CachedLogin {
    at: i64,
    login: GitLogin,
}

fn cache() -> &'static Mutex<HashMap<String, CachedLogin>> {
    static CACHE: OnceLock<Mutex<HashMap<String, CachedLogin>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

pub struct LoginCache;

impl LoginCache {
    pub const TTL: i64 = 3600;

    pub fn get(host: &str, now: i64) -> Option<GitLogin> {
        let guard = cache()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard
            .get(host)
            .filter(|entry| now - entry.at < Self::TTL)
            .map(|entry| entry.login.clone())
    }

    pub fn put(host: &str, login: GitLogin, at: i64) {
        let mut guard = cache()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.insert(host.to_string(), CachedLogin { at, login });
    }

    pub fn forget(host: &str) {
        let mut guard = cache()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.remove(host);
    }

    pub fn clear() {
        let mut guard = cache()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.clear();
    }

    pub fn resolve(host: &str, account: &dyn GitHost, now: i64) -> Result<GitLogin, Unread> {
        if let Some(login) = Self::get(host, now) {
            return Ok(login);
        }
        let login = account.login(host)?;
        Self::put(host, login.clone(), now);
        Ok(login)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Wrong {
    Other(GitLogin),
    Unknown(String),
}

impl Wrong {
    pub fn check(account: &dyn GitHost, repo: &Repo) -> Result<(), Wrong> {
        let login = LoginCache::resolve(repo.host_or_default(), account, clock::now())
            .map_err(|unread| Wrong::Unknown(unread.why))?;
        if repo
            .me
            .as_ref()
            .is_none_or(|me| login.eq_ignore_ascii_case(me))
        {
            Ok(())
        } else {
            Err(Wrong::Other(login))
        }
    }

    pub fn line(&self, repo: &Repo) -> String {
        match self {
            Wrong::Other(login) => format!(
                "{}: GitHub is signed in as {login}, not as {}: nothing is written there",
                repo.name,
                repo.me.as_ref().map_or("", GitLogin::as_str)
            ),
            Wrong::Unknown(why) => {
                format!("{}: GitHub did not say who it posts as: {why}", repo.name)
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/login.rs"]
mod tests;
