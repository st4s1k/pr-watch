//! Screen 2's repos: where you opened or reviewed a PR in the last 90 days (read through gh in two calls), every repo
//! you can see (for the search), and a repo you add by name.
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use prw_core::clock;
use prw_core::gh::{Failed, Gh};
use prw_settings::github;

const DAYS: i64 = 90;
const LIMIT: Duration = Duration::from_secs(60);
/// How long a host's list of repos is kept: the search types often.
const KEPT: Duration = Duration::from_secs(300);
const LIST: &str =
    "user/repos?per_page=100&sort=pushed&affiliation=owner,collaborator,organization_member";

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

#[allow(clippy::disallowed_methods)] // stray until github-owner
fn call(host: &str, args: &[&str]) -> Result<String, String> {
    let args: Vec<String> = args.iter().map(ToString::to_string).collect();
    Gh::find()?
        .call(host, &args, LIMIT)
        .map(|reply| reply.out)
        .map_err(|failed| match failed {
            Failed::TimedOut => "gh did not answer in time".into(),
            Failed::Said(text) => text.chars().take(160).collect(),
        })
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

/// The repos where you opened or reviewed a PR in the last 90 days before `now`, the most worked first.
pub fn worked(host: &str, now: i64) -> Result<Vec<Worked>, String> {
    let since = clock::day(now - DAYS * 86_400);
    let search = |query: String, date: &str| {
        call(
            host,
            &[
                "api",
                "search/issues",
                "--paginate",
                "-X",
                "GET",
                "-f",
                &format!("q={query}"),
                "-f",
                "per_page=100",
                "--jq",
                &format!(".items[] | [.repository_url, .{date}] | @tsv"),
            ],
        )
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

/// A repo you can see and whether it is private.
pub struct Seen {
    pub repo: String,
    pub private: bool,
}

/// Every repo you can see on `host`: your own, your orgs' and where you collaborate, archived ones left out.
pub fn seen(host: &str) -> Result<Vec<Seen>, String> {
    let out = call(
        host,
        &[
            "api",
            LIST,
            "--paginate",
            "--jq",
            r#".[] | select(.archived | not) | [.full_name, (.private | tostring)] | @tsv"#,
        ],
    )?;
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

type Remembered = (Instant, Arc<Vec<Seen>>);
static REMEMBERED: Mutex<Option<HashMap<String, Remembered>>> = Mutex::new(None);

/// `seen`, asked of gh at most every five minutes per host (the first run's search and Settings' search share it).
#[allow(clippy::disallowed_methods)] // stray until app-root
pub fn seen_kept(host: &str) -> Result<Arc<Vec<Seen>>, String> {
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
    let list = Arc::new(seen(host)?);
    held()
        .get_or_insert_with(HashMap::new)
        .insert(host.to_string(), (Instant::now(), list.clone()));
    Ok(list)
}

/// None when gh can read `repo` on `host`, else gh's reason.
pub fn unreadable(host: &str, repo: &str) -> Option<String> {
    github::readable(host, repo)
}

/// The account gh posts as on `host`.
pub fn login(host: &str) -> Result<String, String> {
    github::login_of(host)
}
