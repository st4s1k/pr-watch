//! Whether a release may install now. Every release changes the `prw` the running jobs call, so an update waits for a
//! running job (a session PR Watch started that works): the automatic update waits and says so (`wait_auto`, tried again
//! at the next look); Update asks first, then installs while the jobs go on (finish) or ends them first (stop).
use std::path::Path;

use prw_core::{clock, log, paths, session, store};
use prw_sessions::record;
use serde_json::{json, Value};

use crate::saved;

/// The next try of a waiting automatic update, in seconds.
pub const NEXT: i64 = 300;
pub const NOTHING: &str = "nothing it waited for runs now";

/// What to do when jobs run.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum How {
    Ask,
    Wait,
    Finish,
    Stop,
}

impl How {
    pub fn parse(word: &str) -> Option<How> {
        Some(match word {
            "ask" => How::Ask,
            "wait" => How::Wait,
            "finish" => How::Finish,
            "stop" => How::Stop,
            _ => return None,
        })
    }
}

pub struct Job {
    pub id: String,
    pub pr: String,
    pub kind: String,
}

/// The jobs that run now: the live sessions that start or work.
pub fn running(state_dir: &Path) -> Vec<Job> {
    let Ok(conn) = store::open(&paths::db(state_dir)) else {
        return Vec::new();
    };
    let live: Vec<String> = session::client::list(state_dir)
        .iter()
        .filter_map(|one| one["id"].as_str().map(String::from))
        .collect();
    record::live(&conn)
        .unwrap_or_default()
        .into_iter()
        .filter(|one| {
            matches!(one.state.as_str(), "starting" | "working") && live.contains(&one.id)
        })
        .map(|one| Job {
            id: one.id,
            pr: one.pr,
            kind: one.kind,
        })
        .collect()
}

/// A job in a sentence: "the fix of orders#121", "a fix".
pub fn named(job: &Job) -> String {
    if job.pr.is_empty() {
        format!("a {}", job.kind)
    } else {
        format!("the {} of {}", job.kind, job.pr)
    }
}

/// A job as the Update dialog lists it: "orders#121 · fix".
pub fn row(job: &Job) -> String {
    format!(
        "{} · {}",
        if job.pr.is_empty() {
            "by hand"
        } else {
            &job.pr
        },
        job.kind
    )
}

/// Why a release does not install now.
pub fn why(jobs: &[Job]) -> String {
    let names: Vec<String> = jobs.iter().map(named).collect();
    let listed = match names.as_slice() {
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
        [] => String::new(),
    };
    format!(
        "it changes the prw {listed} {}",
        if names.len() == 1 { "calls" } else { "call" }
    )
}

/// An automatic update of `release` that does not install now and is tried again by itself: `autoWait` (the Update
/// button and its dialog say it), and one actions.log line the first time per release and reason.
pub fn wait_auto(
    state_dir: &Path,
    release: &str,
    why: &str,
    after: i64,
    jobs: Option<Vec<String>>,
) {
    let saved = saved::read(state_dir);
    let before = &saved["autoWait"];
    if (before["release"].as_str(), before["why"].as_str()) != (Some(release), Some(why)) {
        log::action(&format!("auto-update of {release} not now: {why}"));
    }
    let now = clock::now();
    saved::remember(
        state_dir,
        json!({"autoResult": null, "autoWait": {"release": release, "why": why, "at": clock::stamp(now),
            "jobs": jobs, "next": clock::stamp(now + after)}}),
    );
}

/// `wait` (the saved `autoWait`) with its jobs and its why as they are now: none and `NOTHING` when none runs.
pub fn live(state_dir: &Path, wait: &Value) -> Value {
    if wait.is_null() || wait["jobs"].is_null() {
        return wait.clone();
    }
    let jobs = running(state_dir);
    let mut now = wait.clone();
    now["jobs"] = json!(jobs.iter().map(named).collect::<Vec<_>>());
    now["why"] = json!(if jobs.is_empty() {
        NOTHING.to_string()
    } else {
        why(&jobs)
    });
    now
}

/// apply's answer when the release must not install now, else None. `Wait`: tried again by itself; `Ask`: the page
/// asks first; `Finish`: installs, the jobs go on; `Stop`: the jobs end first.
pub fn hold(state_dir: &Path, release: &str, from: &str, how: How) -> Option<Value> {
    let jobs = running(state_dir);
    if jobs.is_empty() {
        return None;
    }
    match how {
        How::Finish => None,
        How::Stop => {
            jobs.iter().for_each(|job| {
                let _ = session::client::end(state_dir, &job.id);
            });
            None
        }
        How::Wait => {
            let why = why(&jobs);
            wait_auto(
                state_dir,
                release,
                &why,
                NEXT,
                Some(jobs.iter().map(named).collect()),
            );
            Some(json!({"ok": false, "waits": true,
                "message": format!("{release} found · not installed now: {why} · it installs when that ends, or press Update")}))
        }
        How::Ask => Some(
            json!({"ok": false, "message": format!("{release} not installed yet: {}", why(&jobs)),
            "ask": {"release": release, "from": from, "running": jobs.iter().map(row).collect::<Vec<_>>(),
                "changes": ["prw"]}}),
        ),
    }
}
