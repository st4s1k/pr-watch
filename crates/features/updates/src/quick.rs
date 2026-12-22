use std::sync::Mutex;
use std::time::Instant;

use prw_core::git::Git;
use prw_core::here::Here;
use prw_core::releasefeed::ReleaseFeed;
use prw_types::reposlug::RepoSlug;
use prw_types::statedir::StateDir;
use prw_types::{clock, uncounted};
use serde_json::json;

use crate::appswap::AppSwap;
use crate::look::{Checked, Look};
use crate::saved::Saved;
use crate::time;

pub(crate) const ETAG: &str = "etag";

static LAST: Mutex<Option<(i64, Instant)>> = Mutex::new(None);

enum Asked {
    Unchanged,
    Changed(String),
    Unknown,
}

impl Asked {
    fn of(feed: Option<&dyn ReleaseFeed>, host: &str, repo: &str, kept: Option<&str>) -> Asked {
        let Some(feed) = feed else {
            return Asked::Unknown;
        };
        let Ok(slug) = repo.parse::<RepoSlug>() else {
            return Asked::Unknown;
        };
        match feed.list_since(host, &slug, kept.map(String::from)) {
            Ok((etag, body)) => {
                let now = etag.unwrap_or_else(|| format!("sha256:{}", AppSwap::sha256_hex(body)));
                if kept == Some(now.as_str()) {
                    Asked::Unchanged
                } else {
                    Asked::Changed(now)
                }
            }
            Err(prw_core::HostError::NotModified(_)) => Asked::Unchanged,
            Err(
                prw_core::HostError::NoProgram
                | prw_core::HostError::LoginUnknown
                | prw_core::HostError::TimedOut
                | prw_core::HostError::Halted(_)
                | prw_core::HostError::Unreached { .. }
                | prw_core::HostError::NoNode(_)
                | prw_core::HostError::Gone(_)
                | prw_core::HostError::Said(_)
                | prw_core::HostError::Garbled { .. }
                | prw_core::HostError::NotJson
                | prw_core::HostError::Json { .. },
            ) => Asked::Unknown,
        }
    }
}

pub(crate) struct Quick<'a> {
    pub state_dir: &'a StateDir,
    pub here: &'a Here,
    pub git: Option<&'a dyn Git>,
    pub feed: Option<&'a dyn ReleaseFeed>,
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
        let Asked::Changed(etag) = Asked::of(self.feed, &host, &repo, kept.as_deref()) else {
            return false;
        };
        let Checked { info, kept } =
            Look::of(self.state_dir, self.here, self.git, self.feed).check(false);
        if kept && info["error"].is_null() && Look::has_release_list(&info) {
            Saved(self.state_dir).remember(json!({ ETAG: etag }));
        }
        true
    }
}

#[cfg(test)]
#[path = "tests/quick.rs"]
mod tests;
