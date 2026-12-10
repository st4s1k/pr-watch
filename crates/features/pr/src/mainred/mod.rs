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

fn unchanged(
    reads: &dyn GitHost,
    repo: &Repo,
    before: Option<&Value>,
    known: Option<&CommitSha>,
    at: &str,
) -> Option<Value> {
    let before = before?;
    if !before["error"].is_null() {
        return None;
    }
    let state = before["state"].as_str()?;
    if matches!(state, "running" | "unknown") {
        return None;
    }
    let commit = before["commit"].as_str().filter(|sha| !sha.is_empty())?;
    let tip = match known {
        Some(sha) => sha.clone(),
        None => reads
            .branch_tips(repo, &[BRANCH.into()], Duration::from_secs(30))
            .ok()?
            .into_iter()
            .find(|one| one.key == BRANCH)?
            .result
            .ok()??,
    };
    if tip.as_str() != commit {
        return None;
    }
    let mut kept = before.clone();
    kept["readAt"] = json!(at);
    Some(kept)
}

pub fn check<S: std::hash::BuildHasher>(
    reads: &dyn GitHost,
    conn: &mut Db,
    repos: &[Repo],
    main_shas: &HashMap<String, CommitSha, S>,
    now: i64,
) -> Vec<Notice> {
    let stamp = clock::stamp(now);
    let at = stamp.as_str();
    let before: Vec<Option<Value>> = repos
        .iter()
        .map(|repo| Main::of(repo.name.as_str()).ci(conn))
        .collect();
    let reads: Vec<Value> = thread::scope(|scope| {
        let tasks: Vec<_> = repos
            .iter()
            .zip(&before)
            .map(|(repo, before)| {
                let known = main_shas.get(repo.name.as_str());
                scope.spawn(move || {
                    unchanged(reads, repo, before.as_ref(), known, at)
                        .unwrap_or_else(|| Ci::at(before.as_ref(), at).read(reads, repo, BRANCH))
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
