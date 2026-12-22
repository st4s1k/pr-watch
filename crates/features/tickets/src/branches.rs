use std::collections::{BTreeMap, HashMap, HashSet};

use crate::Error;
use prw_core::config::Settings;
use prw_core::githost::GitHost;
use prw_core::HostError;
use prw_errors::{Message, Report};
use prw_store::keep;
use prw_store::store::Db;
use prw_types::settings::Repo;
use prw_types::statedir::StateDir;
use prw_types::TicketKey;
use serde_json::{json, Value};

use crate::listing::Listing;
use crate::read;

const NOTE: &str = "ticket-branches";
const SOURCE: &str = "tickets:branches";

pub struct PrefetchedBranches<'a> {
    pub asked: &'a [TicketKey],
    pub by_repo: &'a HashMap<String, Vec<String>>,
    pub cut: &'a HashMap<String, String>,
}

pub struct Branches<'a> {
    pub state_dir: &'a StateDir,
    pub branches: Option<&'a dyn GitHost>,
}

pub fn names(branch: &str, key: &str) -> bool {
    let (branch, key) = (branch.to_lowercase(), key.to_lowercase());
    let alone = |at: usize| {
        let before = branch[..at].chars().next_back();
        let after = branch[at + key.len()..].chars().next();
        !before.is_some_and(char::is_alphanumeric) && !after.is_some_and(char::is_alphanumeric)
    };
    branch.match_indices(&key).any(|(at, _)| alone(at))
}

impl Branches<'_> {
    pub fn open_keys(kept: &Value) -> Vec<TicketKey> {
        let mut keys: Vec<TicketKey> = read::all(kept)
            .into_iter()
            .filter(|row| !read::done(row))
            .filter_map(|row| row["key"].as_str()?.parse().ok())
            .collect();
        keys.sort();
        keys.dedup();
        keys
    }

    pub fn naming(&self, key: &str) -> Result<Vec<String>, Error> {
        let ticket: TicketKey = key.parse().map_err(|_| Error::NoJiraKey(key.to_string()))?;
        let branches = self.branches.ok_or(HostError::NoProgram)?;
        let mut found = Vec::new();
        for repo in Settings::of(self.state_dir).watched() {
            found.extend(
                branches
                    .branches_named(&repo, &ticket)
                    .map_err(|why| Error::Refused(format!("{}: {why}", repo.name)))?
                    .iter()
                    .filter(|branch| names(branch, key))
                    .map(|branch| format!("{}: {branch}", repo.name)),
            );
        }
        Ok(found)
    }

    pub fn kept(conn: &Db) -> Value {
        keep::Keep::on(conn)
            .note_get(NOTE, "all")
            .ok()
            .flatten()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_else(|| json!({}))
    }

    pub fn kept_for(conn: &Db, key: &str) -> Vec<String> {
        Self::kept(conn)[key]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|one| one.as_str().map(String::from))
            .collect()
    }

    pub fn look(&self, conn: &mut Db, data: &Value) -> Vec<String> {
        self.look_with(conn, data, None).0
    }

    pub fn look_with(
        &self,
        conn: &mut Db,
        data: &Value,
        prefetched: Option<&PrefetchedBranches<'_>>,
    ) -> (Vec<String>, Listing) {
        let _part = tracing::info_span!(
            target: "spans",
            "check.part",
            step = "jira",
            part = "ticket_branches"
        )
        .entered();
        let state_dir = self.state_dir;
        let keys: Vec<&str> = read::all(data)
            .into_iter()
            .filter(|row| !read::done(row))
            .filter_map(|row| row["key"].as_str())
            .collect();
        let tickets: Vec<TicketKey> = keys.iter().filter_map(|key| key.parse().ok()).collect();
        let before = Self::kept(conn);
        let mut lines = Vec::new();
        let mut named: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut failed = Vec::new();
        let mut told = Vec::new();
        let repos = Settings::of(state_dir).watched();
        let missing: Vec<TicketKey> = prefetched
            .map(|pref| {
                let asked: HashSet<&TicketKey> = pref.asked.iter().collect();
                tickets
                    .iter()
                    .filter(|key| {
                        #[cfg(test)]
                        count_asked_check(state_dir);
                        !asked.contains(key)
                    })
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        let listings = at_once(&repos, |repo| {
            if let Some(pref) = prefetched {
                if let Some(why) = pref.cut.get(repo.name.as_str()) {
                    return Err(HostError::Said(why.clone()));
                }
                if let Some(held) = pref.by_repo.get(repo.name.as_str()) {
                    if missing.is_empty() {
                        return Ok(held.clone());
                    }
                    let mut combined = held.clone();
                    let more = self
                        .branches
                        .ok_or(HostError::NoProgram)
                        .and_then(|branches| branches.branches(repo, &missing))?;
                    combined.extend(more);
                    combined.sort();
                    combined.dedup();
                    return Ok(combined);
                }
                return Err(HostError::Said("this check could not read the repo".into()));
            }
            self.branches
                .ok_or(HostError::NoProgram)
                .and_then(|branches| branches.branches(repo, &tickets))
        });
        for (repo, listed) in repos.iter().zip(listings) {
            let listed = match listed {
                Ok(listed) => naming_any(repo.name.as_str(), &listed, &keys),
                Err(why) => {
                    let line = format!("{}: {why}", repo.name);
                    if prefetched.is_none_or(|pref| pref.by_repo.contains_key(repo.name.as_str())) {
                        told.push(line.clone());
                    }
                    failed.push(line);
                    had(&before, repo.name.as_str(), &keys)
                }
            };
            for (key, line) in listed {
                named.entry(key).or_default().push(line);
            }
        }
        lines.extend(self.tell(&told));
        if let Err(failure) = keep::Keep::on(conn).note_put(NOTE, "all", &json!(named).to_string())
        {
            lines.push(format!(
                "the branches on origin are not kept: {}",
                failure.line
            ));
        }
        (lines, Listing::Read { named, failed })
    }

    fn tell(&self, failed: &[String]) -> Option<String> {
        let count = failed.len();
        let repos = if count == 1 { "repo" } else { "repos" };
        let what = (count > 0).then(|| format!("origin cannot be read for {count} {repos}"));
        prw_errors::Record::superseded(self.state_dir, SOURCE, what.as_deref());
        let what = what?;
        let mut error = Report::new(SOURCE, "warning", &what);
        error.detail = Some(failed.join("\n"));
        error.fix_hint =
            Some("The last branches it read are kept; it is tried again at the next check.".into());
        error.send(self.state_dir);
        let why: Vec<String> = failed.iter().map(|one| Message(one).one_line()).collect();
        Some(format!("{what}: {}", why.join("; ")))
    }
}

#[cfg(test)]
static ASKED_CHECKS: std::sync::Mutex<BTreeMap<std::path::PathBuf, usize>> =
    std::sync::Mutex::new(BTreeMap::new());

#[cfg(test)]
fn count_asked_check(state_dir: &StateDir) {
    *ASKED_CHECKS
        .lock()
        .unwrap()
        .entry(state_dir.db())
        .or_default() += 1;
}

#[cfg(test)]
pub(crate) fn asked_checks(state_dir: &StateDir) -> usize {
    ASKED_CHECKS
        .lock()
        .unwrap()
        .get(&state_dir.db())
        .copied()
        .unwrap_or(0)
}

fn at_once<T: Send>(
    repos: &[Repo],
    list: impl Fn(&Repo) -> Result<T, HostError> + Sync,
) -> Vec<Result<T, HostError>> {
    let dispatch = tracing::dispatcher::get_default(Clone::clone);
    std::thread::scope(|scope| {
        let jobs: Vec<_> = repos
            .iter()
            .map(|repo| {
                let list = &list;
                let dispatch = dispatch.clone();
                scope.spawn(move || tracing::dispatcher::with_default(&dispatch, || list(repo)))
            })
            .collect();
        jobs.into_iter()
            .map(|job| {
                job.join()
                    .unwrap_or_else(|_| Err(HostError::Said("the listing stopped".into())))
            })
            .collect()
    })
}

fn naming_any(repo: &str, listed: &[String], keys: &[&str]) -> Vec<(String, String)> {
    keys.iter()
        .flat_map(|key| {
            listed
                .iter()
                .filter(|branch| names(branch, key))
                .map(|branch| ((*key).to_string(), format!("{repo}: {branch}")))
        })
        .collect()
}

fn had(before: &Value, repo: &str, keys: &[&str]) -> Vec<(String, String)> {
    let prefix = format!("{repo}: ");
    let mut had = Vec::new();
    for (key, list) in before.as_object().into_iter().flatten() {
        let lines = list
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str);
        if keys.contains(&key.as_str()) {
            had.extend(
                lines
                    .filter(|line| line.starts_with(&prefix))
                    .map(|line| (key.clone(), line.to_string())),
            );
        }
    }
    had
}

#[cfg(test)]
#[path = "tests/branches.rs"]
mod tests;
