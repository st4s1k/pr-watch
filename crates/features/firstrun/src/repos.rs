//! Screen 2's repos: where you opened or reviewed a PR in the last 90 days (read through gh in two calls), every repo
//! you can see (for the search), and a repo you add by name.
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::Error;
use prw_core::clock;
use prw_core::github::Github;
use prw_settings::github;
use serde_json::{json, Value};

const DAYS: i64 = 90;
/// How long a host's list of repos is kept: the search types often.
const KEPT: Duration = Duration::from_secs(300);

/// Where you worked: the repo with how many PRs you opened and reviewed.
pub struct Worked {
    pub repo: String,
    pub prs: usize,
    pub reviews: usize,
}

impl Worked {
    /// "12 PRs · 31 reviews".
    pub fn why(&self) -> String {
        let plural = |count: usize, word: &str| {
            format!("{count} {word}{}", if count == 1 { "" } else { "s" })
        };
        let parts: Vec<String> = [(self.prs, "PR"), (self.reviews, "review")]
            .iter()
            .filter(|(count, _)| *count > 0)
            .map(|(count, word)| plural(*count, word))
            .collect();
        parts.join(" · ")
    }
}

/// The repo and the day of each line of a search: `<repository_url>\t<date>`, from `since` on.
fn lines(out: &str, since: &str) -> Vec<String> {
    out.lines()
        .filter_map(|line| {
            let (url, date) = line.split_once('\t')?;
            let repo = url.split("/repos/").nth(1)?;
            (date.get(..10)? >= since).then(|| repo.to_string())
        })
        .collect()
}

impl Worked {
    /// The repos where you opened or reviewed a PR in the last 90 days before `now`, the most worked first.
    pub fn of_host(host: &str, now: i64) -> Result<Vec<Worked>, Error> {
        let since = clock::day(now - DAYS * 86_400);
        let github = Github::find()?;
        let search = |query: String, date: &str| {
            github
                .searched(host, &query, date)
                .map(|out| lines(&out, &since))
        };
        let opened = search(format!("is:pr author:@me created:>={since}"), "created_at")?;
        let reviewed = search(
            format!("is:pr reviewed-by:@me updated:>={since}"),
            "updated_at",
        )?;
        let mut counts: BTreeMap<String, (usize, usize)> = BTreeMap::new();
        for repo in opened {
            counts.entry(repo).or_default().0 += 1;
        }
        for repo in reviewed {
            counts.entry(repo).or_default().1 += 1;
        }
        let mut found: Vec<Worked> = counts
            .into_iter()
            .map(|(repo, (prs, reviews))| Worked { repo, prs, reviews })
            .collect();
        found.sort_by(|a, b| {
            (b.prs + b.reviews)
                .cmp(&(a.prs + a.reviews))
                .then(a.repo.cmp(&b.repo))
        });
        Ok(found)
    }
}

/// A repo you can see and whether it is private.
pub struct Seen {
    pub repo: String,
    pub private: bool,
}

type Remembered = (Instant, Arc<Vec<Seen>>);
static REMEMBERED: Mutex<Option<HashMap<String, Remembered>>> = Mutex::new(None);

impl Seen {
    /// Every repo you can see on `host`: your own, your orgs' and where you collaborate, archived ones left out.
    pub fn of_host(host: &str) -> Result<Vec<Seen>, Error> {
        let out = Github::find().and_then(|github| github.visible(host))?;
        Ok(out
            .lines()
            .filter_map(|line| {
                let (repo, private) = line.split_once('\t')?;
                Some(Seen {
                    repo: repo.into(),
                    private: private == "true",
                })
            })
            .collect())
    }

    /// `of_host`, asked of gh at most every five minutes per host (the first run's search and Settings' search share it).
    #[allow(clippy::disallowed_methods)] // stray until app-root
    pub fn kept(host: &str) -> Result<Arc<Vec<Seen>>, Error> {
        let held = || {
            REMEMBERED
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
        };
        if let Some((at, list)) = held().get_or_insert_with(HashMap::new).get(host) {
            if at.elapsed() < KEPT {
                return Ok(list.clone());
            }
        }
        let list = Arc::new(Seen::of_host(host)?);
        held()
            .get_or_insert_with(HashMap::new)
            .insert(host.to_string(), (Instant::now(), list.clone()));
        Ok(list)
    }

    /// `[{repo, private, watched}]` for `list`: `watched` when config.json's `repos` (`raw`) holds the repo, case ignored.
    pub fn answer(list: &[Seen], raw: &Value) -> Value {
        let watched: Vec<String> = raw["repos"]
            .as_array()
            .map(|entries| {
                entries
                    .iter()
                    .filter_map(|entry| entry["repo"].as_str())
                    .map(str::to_lowercase)
                    .collect()
            })
            .unwrap_or_default();
        list.iter()
            .map(|one| {
                json!({
                    "repo": one.repo,
                    "private": one.private,
                    "watched": watched.contains(&one.repo.to_lowercase()),
                })
            })
            .collect()
    }
}

/// None when gh can read `repo` on `host`, else gh's reason.
pub fn unreadable(host: &str, repo: &str) -> Option<String> {
    github::readable(host, repo)
}

/// The account gh posts as on `host`.
pub fn login(host: &str) -> Result<String, Error> {
    Ok(github::login_of(host)?)
}

#[cfg(test)]
#[path = "tests/repos.rs"]
mod tests;
