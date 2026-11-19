//! Main's own CI in each repo (the old app's mainred). At each check one read per repo of the check runs on main's
//! newest commit, kept with the repo (`repos[].mainCi`, the dot before its name), and one notification when main goes
//! red and one when it is green again. Only a settled state counts, red or green: none comes while checks run, for a
//! main with no checks, for a read that failed, or for a run again that fails again. A repo's first sight tells
//! nothing. The two share a group per repo: green again takes the place of its red.
mod ci;
mod turn;

use std::thread;

use prw_core::clock;
use prw_core::github::Github;
use prw_core::keep;
use prw_core::log;
use prw_core::notify::Notice;
use prw_core::settings::Repo;
use prw_core::store::Connection;
use serde_json::Value;

use self::ci::Ci;
use self::turn::Turn;

/// The branch whose checks are read: every repo's main.
pub const BRANCH: &str = "main";

const CI: &str = "main-ci";
const TURN: &str = "main-turn";

/// One repo's main as the checks keep it.
pub struct Main<'a> {
    repo: &'a str,
}

impl<'a> Main<'a> {
    pub fn of(repo: &'a str) -> Main<'a> {
        Main { repo }
    }

    fn note(&self, conn: &Connection, kind: &str) -> Option<Value> {
        let text = keep::Keep::on(conn).note_get(kind, self.repo).ok()??;
        serde_json::from_str(&text).ok()
    }

    /// The repo's main as the last check kept it (`state`, `sha`, `failing`, `redSince`, `readAt`, `error` …); None:
    /// never read.
    pub fn ci(&self, conn: &Connection) -> Option<Value> {
        self.note(conn, CI)
    }

    /// Whether main's checks are red as the last check kept them; None when they were never read well.
    pub fn red(&self, conn: &Connection) -> Option<bool> {
        let state = self.ci(conn)?["state"].as_str()?.to_string();
        (state != "unknown").then_some(state == "red")
    }

    fn keep_note(&self, conn: &mut Connection, kind: &str, value: &Value) -> bool {
        match keep::Keep::on(conn).note_put(kind, self.repo, &value.to_string()) {
            Ok(()) => true,
            Err(why) => {
                log::action(&why.line);
                false
            }
        }
    }
}

/// Main's run of one commit (a merge commit) at `at`, judged by `Ci::of`: `state` green, running, red, none, or unknown
/// with `error`.
pub fn run_of(github: &Github, repo: &Repo, sha: &str, at: &str) -> Value {
    Ci::at(None, at).read(github, repo, sha)
}

/// The check's turn: main's CI read for each of `repos` (in parallel), kept, and the notifications of the repos whose
/// main went red or green again. What is settled is kept before they are returned: a turn is never told twice.
pub fn check(github: &Github, conn: &mut Connection, repos: &[Repo], now: i64) -> Vec<Notice> {
    let stamp = clock::stamp(now);
    let at = stamp.as_str();
    let before: Vec<Option<Value>> = repos
        .iter()
        .map(|repo| Main::of(&repo.name).ci(conn))
        .collect();
    let reads: Vec<Value> = thread::scope(|scope| {
        let tasks: Vec<_> = repos
            .iter()
            .zip(&before)
            .map(|(repo, before)| {
                scope.spawn(move || Ci::at(before.as_ref(), at).read(github, repo, BRANCH))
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
    let mut notices = Vec::new();
    for (repo, now_ci) in repos.iter().zip(reads) {
        let main = Main::of(&repo.name);
        if !main.keep_note(conn, CI, &now_ci) {
            continue;
        }
        let was = main.note(conn, TURN);
        let (notice, kept) = Turn::at(repo, at).of(&now_ci, was.as_ref());
        if main.keep_note(conn, TURN, &kept) {
            notices.extend(notice);
        }
    }
    notices
}
