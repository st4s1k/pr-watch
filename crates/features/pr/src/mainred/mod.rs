mod ci;
mod turn;

use std::collections::HashMap;
use std::thread;
use std::time::Duration;

use prw_core::githost::GitHost;
use prw_core::log;
use prw_core::notify::Notice;
use prw_store::keep;
use prw_store::store::Db;
use prw_types::clock;
use prw_types::commitsha::CommitSha;
use prw_types::settings::Repo;
use serde_json::{json, Value};

use self::ci::Ci;
use self::turn::Turn;

pub const BRANCH: &str = "main";

const CI: &str = "main-ci";
const TURN: &str = "main-turn";
const TIP_TIMEOUT: Duration = Duration::from_secs(10);

pub struct Main<'a> {
    repo: &'a str,
}

impl<'a> Main<'a> {
    pub fn of(repo: &'a str) -> Main<'a> {
        Main { repo }
    }

    fn note(&self, conn: &Db, kind: &str) -> Option<Value> {
        let text = keep::Keep::on(conn).note_get(kind, self.repo).ok()??;
        serde_json::from_str(&text).ok()
    }

    pub fn ci(&self, conn: &Db) -> Option<Value> {
        self.note(conn, CI)
    }

    pub fn red(&self, conn: &Db) -> Option<bool> {
        let state = self.ci(conn)?["state"].as_str()?.to_string();
        (state != "unknown").then_some(state == "red")
    }

    pub fn turn(&self, conn: &mut Db, repo: &Repo, ci: &Value, at: &str) -> Option<Notice> {
        if !self.keep_note(conn, CI, ci) {
            return None;
        }
        let was = self.note(conn, TURN);
        let (notice, kept) = Turn::at(repo, at).of(ci, was.as_ref());
        if !self.keep_note(conn, TURN, &kept) {
            return None;
        }
        notice
    }

    fn keep_note(&self, conn: &mut Db, kind: &str, value: &Value) -> bool {
        match keep::Keep::on(conn).note_put(kind, self.repo, &value.to_string()) {
            Ok(()) => true,
            Err(why) => {
                log::action(&why.line);
                false
            }
        }
    }
}

pub fn run_of(reads: &dyn GitHost, repo: &Repo, sha: &str, at: &str) -> Value {
    Ci::at(None, at).read(reads, repo, sha)
}

fn read_one(
    reads: &dyn GitHost,
    repo: &Repo,
    before: Option<&Value>,
    known: Option<&CommitSha>,
    at: &str,
) -> Value {
    let _part = tracing::info_span!(
        target: "spans",
        "check.part",
        step = "cards",
        part = "main_ci_repo",
        repo = repo.name.as_str()
    )
    .entered();
    let ci = Ci::at(before, at);
    let Some(before) = before.filter(|one| {
        one["error"].is_null()
            && !matches!(one["state"].as_str(), None | Some("running" | "unknown"))
    }) else {
        return ci.read(reads, repo, BRANCH);
    };
    let Some(commit) = before["commit"].as_str().filter(|sha| !sha.is_empty()) else {
        return ci.read(reads, repo, BRANCH);
    };
    let tip = match known {
        Some(sha) => Some(sha.clone()),
        None => match reads.branch_tips(repo, &[BRANCH.into()], TIP_TIMEOUT) {
            Ok(tips) => tips
                .into_iter()
                .find(|one| one.key == BRANCH)
                .and_then(|one| one.result.ok().flatten()),
            Err(why) => return ci.failed(&why.to_string()),
        },
    };
    if tip.as_ref().map(CommitSha::as_str) == Some(commit) {
        let mut kept = before.clone();
        kept["readAt"] = json!(at);
        return kept;
    }
    ci.read(reads, repo, BRANCH)
}

pub fn check<S: std::hash::BuildHasher>(
    reads: &dyn GitHost,
    conn: &mut Db,
    repos: &[Repo],
    main_shas: &HashMap<String, CommitSha, S>,
    now: i64,
) -> Vec<Notice> {
    let _part =
        tracing::info_span!(target: "spans", "check.part", step = "cards", part = "main_ci")
            .entered();
    let stamp = clock::stamp(now);
    let at = stamp.as_str();
    let before: Vec<Option<Value>> = repos
        .iter()
        .map(|repo| Main::of(repo.name.as_str()).ci(conn))
        .collect();
    let dispatch = tracing::dispatcher::get_default(Clone::clone);
    let reads: Vec<Value> = thread::scope(|scope| {
        let tasks: Vec<_> = repos
            .iter()
            .zip(&before)
            .map(|(repo, before)| {
                let known = main_shas.get(repo.name.as_str());
                let dispatch = dispatch.clone();
                scope.spawn(move || {
                    tracing::dispatcher::with_default(&dispatch, || {
                        read_one(reads, repo, before.as_ref(), known, at)
                    })
                })
            })
            .collect();
        tasks
            .into_iter()
            .zip(&before)
            .map(|(task, before)| {
                task.join()
                    .unwrap_or_else(|_| Ci::at(before.as_ref(), at).failed("a read panicked"))
            })
            .collect()
    });
    repos
        .iter()
        .zip(reads)
        .filter_map(|(repo, ci)| Main::of(repo.name.as_str()).turn(conn, repo, &ci, at))
        .collect()
}

#[cfg(test)]
#[path = "tests/main.rs"]
mod tests;
