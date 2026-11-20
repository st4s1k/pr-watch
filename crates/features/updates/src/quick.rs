//! The quick look between two full looks: one conditional request for the release list, the ETag of the last answer in
//! `If-None-Match`. Unchanged is a 304, tiny and, with a gh login, not counted against the API limit; changed (or the
//! first one), the full look runs at once. A list that gives no ETag (a fake in a test) stands in as its hash.
use std::sync::Mutex;
use std::time::Instant;

use prw_core::github::Github;
use prw_core::here::Here;
use prw_core::statedir::StateDir;
use prw_core::{clock, uncounted};
use serde_json::json;

use crate::appswap::AppSwap;
use crate::look::Look;
use crate::releases::Release;
use crate::saved::Saved;
use crate::time;

/// The saved key of the list's ETag at the last quick look.
const ETAG: &str = "etag";

/// When the last quick look ran: the wall clock (a sleep or a pause since shows in `uncounted`) and the awake one.
static LAST: Mutex<Option<(i64, Instant)>> = Mutex::new(None);

/// How a conditional request for the list came out.
enum Asked {
    Unchanged,
    Changed(String),
    /// Neither answered: the full look's own schedule stays.
    Unknown,
}

impl Asked {
    /// The ETag in a response's head (`gh api -i`), and the body after it; a text with no head is all body.
    fn split(out: &str) -> (Option<String>, &str) {
        if !out.starts_with("HTTP/") {
            return (None, out);
        }
        let (head, body) = out
            .split_once("\r\n\r\n")
            .or_else(|| out.split_once("\n\n"))
            .unwrap_or((out, ""));
        let etag = head.lines().find_map(|line| {
            let (name, value) = line.split_once(':')?;
            name.eq_ignore_ascii_case("etag")
                .then(|| value.trim().to_string())
        });
        (etag, body)
    }

    fn of(host: &str, repo: &str, kept: Option<&str>) -> Asked {
        let Ok(github) = Github::find() else {
            return Asked::Unknown;
        };
        let path = Release::list_path(repo);
        let condition = kept.map(|etag| format!("If-None-Match: {etag}"));
        let mut args = vec!["api", &path, "-i"];
        if let Some(condition) = &condition {
            args.extend(["-H", condition]);
        }
        match github.read_on(host, &args) {
            Ok(out) => {
                let (etag, body) = Asked::split(&out);
                let now = etag.unwrap_or_else(|| format!("sha256:{}", AppSwap::sha256_hex(body)));
                if kept == Some(now.as_str()) {
                    Asked::Unchanged
                } else {
                    Asked::Changed(now)
                }
            }
            // gh exits 1 on a 304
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

/// The quick look of one state folder.
pub(crate) struct Quick<'a> {
    pub state_dir: &'a StateDir,
}

impl Quick<'_> {
    /// A full look just ran: the next quick look is `QUICK_EVERY` away.
    #[allow(clippy::disallowed_methods)] // stray until app-root
    pub fn mark() {
        if let Ok(mut last) = LAST.lock() {
            *last = Some((clock::now(), Instant::now()));
        }
    }

    /// The quick look when it is due: a full look at once when the list changed. True when it ran a full look.
    #[allow(clippy::disallowed_methods)] // stray until app-root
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
            *last = Some((wall, Instant::now()));
        }
        let Ok(here) = Here::find() else {
            return false;
        };
        let git = here.git().ok();
        let Some((host, repo)) = here.upstream(git.as_ref()) else {
            return false;
        };
        let kept = Saved(self.state_dir).read()[ETAG]
            .as_str()
            .map(String::from);
        let Asked::Changed(etag) = Asked::of(&host, &repo, kept.as_deref()) else {
            return false;
        };
        let info = Look::of(self.state_dir).check(false);
        if info["error"].is_null() {
            Saved(self.state_dir).remember(json!({ ETAG: etag }));
        }
        true
    }
}
