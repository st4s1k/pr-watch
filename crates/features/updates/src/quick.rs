use std::sync::Mutex;
use std::time::Instant;

use prw_core::branches::Branches;
use prw_core::git::Git;
use prw_core::here::Here;
use prw_types::reposlug::RepoSlug;
use prw_types::statedir::StateDir;
use prw_types::{clock, uncounted};
use serde_json::json;

use crate::appswap::AppSwap;
use crate::look::Look;
use crate::saved::Saved;
use crate::time;

const ETAG: &str = "etag";

static LAST: Mutex<Option<(i64, Instant)>> = Mutex::new(None);

enum Asked {
    Unchanged,
    Changed(String),
    Unknown,
}

impl Asked {
    fn of(branches: Option<&dyn Branches>, host: &str, repo: &str, kept: Option<&str>) -> Asked {
        let Some(branches) = branches else {
            return Asked::Unknown;
        };
        let Ok(slug) = repo.parse::<RepoSlug>() else {
            return Asked::Unknown;
        };
        match branches.release_list_since(host, &slug, kept.map(String::from)) {
            Ok((etag, body)) => {
                let now = etag.unwrap_or_else(|| format!("sha256:{}", AppSwap::sha256_hex(body)));
                if kept == Some(now.as_str()) {
                    Asked::Unchanged
                } else {
                    Asked::Changed(now)
                }
            }
            Err(prw_core::GithubError::NotModified(_)) => Asked::Unchanged,
            Err(
                prw_core::GithubError::NoGh
                | prw_core::GithubError::GhTimedOut
                | prw_core::GithubError::NoNode(_)
                | prw_core::GithubError::Gone(_)
                | prw_core::GithubError::Gh(_)
                | prw_core::GithubError::Garbled { .. }
                | prw_core::GithubError::NotJson
                | prw_core::GithubError::Json { .. },
            ) => Asked::Unknown,
        }
    }
}

pub(crate) struct Quick<'a> {
    pub state_dir: &'a StateDir,
    pub here: &'a Here,
    pub git: Option<&'a dyn Git>,
    pub branches: Option<&'a dyn Branches>,
}

impl Quick<'_> {
    pub fn mark() {
        if let Ok(mut last) = LAST.lock() {
            *last = Some((clock::now(), clock::begin()));
        }
    }

    pub fn run(&self, interval: i64) -> bool {
        {
            let Ok(mut last) = LAST.lock() else {
                return false;
            };
            let wall = clock::now();
            let since = last.map(|(_, at)| clock::elapsed(at));
            let slept = last.map_or(0, |(then, _)| uncounted::since(then, wall));
            if !time::quick_due(interval, since, slept) {
                return false;
            }
            *last = Some((wall, clock::begin()));
        }
        let Some((host, repo)) = self.here.upstream(self.git) else {
            return false;
        };
        let kept = Saved(self.state_dir).read()[ETAG]
            .as_str()
            .map(String::from);
        let Asked::Changed(etag) = Asked::of(self.branches, &host, &repo, kept.as_deref()) else {
            return false;
        };
        let info = Look::of(self.state_dir, self.here, self.git, self.branches).check(false);
        if info["error"].is_null() {
            Saved(self.state_dir).remember(json!({ ETAG: etag }));
        }
        true
    }
}

#[cfg(test)]
#[path = "tests/quick.rs"]
mod tests;
