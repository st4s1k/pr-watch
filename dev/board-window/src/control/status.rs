// `status` (twin of runner/ts/control.ts's status): what runs, the tests job's state, who holds the lock on origin, the log's last
// lines. A runner held by anything never says "running".
use super::holds::{held, held_words, read};
use super::runners::TESTS;
use super::{lines, World};
use crate::cmds::told::Told;
use crate::reader::doctors::LANES;
use crate::reader::holds::iso;
use crate::reader::originlock::{file, LockFile};
use crate::reader::when::When;

/// " since 14:41" (pr-watch's way to say a time), "" when it has no time
fn since(lock: &LockFile, now: &jiff::Zoned) -> String {
    iso(&lock.since).map_or(String::new(), |at| format!(" since {}", When::said(at, now)))
}

/// Why no build starts, "" while this Mac may build (or holds nothing)
pub(crate) fn lock_words(lock: Option<&LockFile>, now: &jiff::Zoned) -> String {
    match lock {
        None => String::new(),
        Some(l) if l.offline && l.mine => "no network: the lock on origin is not renewed, so no new build starts".into(),
        Some(l) if l.offline => "no network: the lock on origin cannot be taken, so no build starts".into(),
        Some(l) if l.mine => String::new(),
        Some(l) => format!("another Mac runs the builds: {}{}", l.host, since(l, now)),
    }
}

/// The words above, or who holds the lock here
fn lock_line(lock: Option<&LockFile>, now: &jiff::Zoned) -> String {
    let words = lock_words(lock, now);
    match lock {
        _ if !words.is_empty() => words,
        Some(l) if l.mine => format!("lock on origin: this Mac's ({}){}", l.host, since(l, now)),
        _ => "lock on origin: none held".into(),
    }
}

/// prw-dev run status
pub(crate) fn status(w: &World) -> Told {
    let holds = read(&w.dir());
    let stopped = w.there("STOPPED");
    let line_of = |id: &str| {
        let row = LANES.iter().find(|l| l.0 == id).expect("the lanes table has every lane id asked for");
        let (label, up) = (row.3, w.tmux.has(row.4));
        let x = held(&holds, stopped, id);
        if x.held == "running" {
            format!("{label}: {}", if up { "running" } else { "not running" })
        } else {
            format!("{label}: {}{}", if up { "" } else { "not running, " }, held_words(&x))
        }
    };
    let mut said: Vec<String> = LANES.iter().take(5).map(|l| line_of(l.0)).collect();
    let job = held(&holds, stopped, "suite").held == "running" && w.tmux.has(TESTS); // a job that runs, held by nothing, says its state
    said.push(if job {
        let state: String = w.read("tests-job.json").chars().filter(|c| *c != '\n' && *c != ' ').take(160).collect();
        format!("{}: {state}", LANES.iter().find(|l| l.0 == "suite").map_or("", |l| l.3))
    } else {
        line_of("suite")
    });
    said.push(line_of("errors"));
    said.push(lock_line(file(&w.read("origin-lock.json")).as_ref(), &w.now));
    let log = w.read("queue.log");
    let all: Vec<&str> = log.lines().collect();
    said.extend(all[all.len().saturating_sub(8)..].iter().map(|l| l.to_string()));
    lines(&said)
}
