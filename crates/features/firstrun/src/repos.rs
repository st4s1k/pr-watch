use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::Error;
use prw_core::account::Account;
use prw_core::config::Settings;
use prw_settings::github;
use prw_types::clock;
use prw_types::settings::Repo;
use serde_json::{json, Value};

const DAYS: i64 = 90;
const KEPT: Duration = Duration::from_secs(300);

pub struct Worked {
    pub repo: String,
    pub prs: usize,
    pub reviews: usize,
}

impl Worked {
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
    pub fn of_host(account: &dyn Account, host: &str, now: i64) -> Result<Vec<Worked>, Error> {
        let since = clock::day(now - DAYS * 86_400);
        let search = |query: String, fields: &[&'static str]| {
            account
                .searched(host, &query, fields)
                .map(|out| lines(&out, &since))
        };
        let opened = search(
            format!("is:pr author:@me created:>={since}"),
            &["created_at"],
        )?;
        let reviewed = search(
            format!("is:pr reviewed-by:@me updated:>={since}"),
            &["updated_at"],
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

pub struct Seen {
    pub repo: String,
    pub private: bool,
}

type Remembered = (Instant, Arc<Vec<Seen>>);
static REMEMBERED: Mutex<Option<HashMap<String, Remembered>>> = Mutex::new(None);

impl Seen {
    pub fn of_host(account: &dyn Account, host: &str) -> Result<Vec<Seen>, Error> {
        let out = account.visible(host)?;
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

    pub fn kept(host: &str, account: &dyn Account) -> Result<Arc<Vec<Seen>>, Error> {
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

pub fn unreadable(account: Result<&dyn Account, &str>, host: &str, repo: &str) -> Option<String> {
    github::readable(account, host, repo)
}

pub fn login(account: Result<&dyn Account, &str>, host: &str) -> Result<String, Error> {
    Ok(github::login_of(account, host)?)
}

#[cfg(test)]
#[path = "tests/repos.rs"]
mod tests;
