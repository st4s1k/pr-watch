// What the watchdog does about a lane's trouble: a release that failed gets a doctor, then a cut; a runner that stopped with a
// word of its own gets a doctor, then starts again; a lane gone with no word starts again; a stage or session stuck gets a
// doctor, and still stuck after it the lane restarts. Twin of these parts of runner/ts/watchdog.ts, which is gone.
use super::doctor::{doctor, one_more, Cure};
use super::lanes::Lane;
use super::look::{ended, life_of, procs_of, release_in, said, stop_in, stuck_in, Look};
use super::{look_at, mark, see_now, seen, WatchWorld};
use crate::program::Program;
use crate::control::holds::OFF_WHY;
use crate::control::builder::LaneBuilder;
use crate::control::runners::{LoopSessions, TESTS};
use crate::progress::lines::hm;
use crate::reader::hang::{awake, hours_minutes, usually};
use crate::reader::procs::labels;
use crate::ship::short;
use jiff::Timestamp;
use regex::Regex;
use std::path::Path;

const SEEN_STUCK: &str = ".watchdog-stuck"; // the stuck stages a doctor had: "<lane> <stage> <id>", a line each
const CLAUDE_QUIET: &str = ".watchdog-claude-quiet"; // the stuck one it said "Claude is not answering" for
const NOT_STUCK: &str = "not stuck"; // what a doctor says of a build that runs fine
const LOGIN_FAILED: &str = "login-failed"; // state/login-failed: a session ended on the login
/// The tmux session that cuts a release again: the watchdog never waits for the ship lock
pub const CUT: &str = "pr-watch-release-again";
/// Loops that start again whenever their session is gone, seen running before or not (2026-10-15: the tests job ended at
/// 03:08 and nothing started it again)
const ALWAYS: [&str; 1] = [TESTS];

/// The lane started again: a runner (a build first, when one was being shipped), else its loop
fn start_lane(w: &mut dyn WatchWorld, l: &Lane, first: &str) {
    if l.runner {
        w.start_runner(l.tmux, first);
    } else {
        w.start_loop(l.tmux);
    }
}

/// The lane ended and started again; a runner the maintainer asked to stop after its item still stops after it
pub fn restart_lane(w: &mut dyn WatchWorld, l: &Lane, first: &str) {
    let id = LoopSessions::key_of(l.tmux);
    let kept = w.holds().stopped.get(id).cloned().filter(|_| l.runner);
    w.kill(l.tmux);
    start_lane(w, l, first);
    if let Some(stop) = kept {
        w.keep_stop(id, &stop);
    }
}

/// What the doctor did, after its words: the lane started again, a release cut again, the lane restarted
fn after(words: &str, then: &str) -> String {
    if then.is_empty() { words.to_string() } else { format!("{words}; {then}") }
}

/// LANE= of that runner ("" for the feature runner), then BUILDER= for builder 2 up
fn env_of(l: &Lane) -> String {
    let Some(LaneBuilder { row, n }) = LaneBuilder::of_tmux(l.tmux) else { return String::new() };
    let state = if row.0 == "app" { "" } else { row.1 };
    if n >= 2 { format!("{state} BUILDER={n}") } else { state.to_string() }
}

/// A release that failed: one doctor, then cut again
pub fn release(w: &mut dyn WatchWorld, l: &Lane, k: &Look) -> bool {
    let from = seen(w, l, k.lines);
    let Some((n, line, version)) = release_in(k.lines, from) else { return false };
    mark(w, l, k.lines, n + 1);
    let what = format!("release {version} failed");
    if w.tagged(&version) {
        w.say(&format!("watchdog: {} {what}, since released", l.name)); // cut since: no doctor, no cut
        return true;
    }
    let task = format!(
        "{}'s release {version} failed (\"{}\"). Find why and fix its cause; the watchdog cuts it again after you (prw-dev run release again), so do not cut it yourself",
        l.name,
        said(&line).trim()
    );
    let cure = doctor(w, l, &what, &task);
    if matches!(cure, Cure::Again | Cure::Held) {
        mark(w, l, k.lines, n);
    }
    if cure == Cure::Held {
        return false; // Doctors is paused: the look goes on to the next lane
    }
    let Cure::Done { words, sha } = cure else { return true };
    let busy = w.has(CUT);
    if !busy {
        // the doctor's own commit is pushed first (a push releases nothing), then the cut again: never a cut without it
        let run = format!("LANE={} {}", env_of(l), Program::run_line(Path::new(&w.tools())));
        let again = format!("{run} release again");
        w.start(CUT, &if sha.is_empty() { again } else { format!("{run} push {sha} && {again}") });
    }
    let then = match (busy, sha.is_empty()) {
        (true, _) => "a cut runs already".to_string(),
        (false, true) => "cut again".to_string(),
        (false, false) => format!("the doctor's {} pushed, cut again", short(&sha)),
    };
    w.say(&format!("watchdog: {} {what}: {}", l.name, after(&words, &then)));
    true
}

/// A runner that stopped with a word of its own: one doctor, then it starts again (not while the login fails: no doctor, it
/// starts again and waits for the login); one gone with no word starts again
pub fn down(w: &mut dyn WatchWorld, l: &Lane, k: &Look, was_up: bool) -> bool {
    let from = seen(w, l, k.lines);
    if let Some((n, line)) = stop_in(k.lines, from).filter(|_| l.runner) {
        mark(w, l, k.lines, n + 1);
        let word = said(&line).trim();
        let what = format!("stopped ({word})");
        if !w.read(LOGIN_FAILED).is_empty() {
            start_lane(w, l, ""); // a session ended on the login: nothing a doctor can fix
            w.say(&format!("watchdog: {} {what}: the login fails, no doctor; started again, it waits for the login", l.name));
            return true;
        }
        let cure = doctor(w, l, &what, &format!("{} stopped; its last word: \"{word}\"", l.name));
        if matches!(cure, Cure::Again | Cure::Held) {
            mark(w, l, k.lines, n);
        }
        if cure == Cure::Held {
            return false; // Doctors is paused: the look goes on to the next lane
        }
        let Cure::Done { words, sha } = cure else { return true };
        start_lane(w, l, &sha);
        let first = if sha.is_empty() { String::new() } else { format!(", {} first", short(&sha)) };
        w.say(&format!("watchdog: {} {what}: {}", l.name, after(&words, &format!("started again{first}"))));
        return true;
    }
    let off = w.holds().waiting.get(LoopSessions::key_of(l.tmux)).is_some_and(|why| why == OFF_WHY);
    if (!was_up && !ALWAYS.contains(&l.tmux)) || off || (l.runner && ended(k.lines)) {
        return false; // never seen running, turned off by you, or it said why it ended
    }
    let last = k.lines.last().map(|line| format!(" (last: {})", said(line).trim())).unwrap_or_default();
    let what = format!("stopped with no word of its own{last}");
    if one_more(w, l, &what) {
        start_lane(w, l, "");
        w.say(&format!("watchdog: {} {what}: started it again", l.name));
    }
    true
}

/// That hang may get a doctor again: its doctor did not run, or its session went on after it (a later hang is another)
pub fn forget(w: &mut dyn WatchWorld, key: &str) {
    let kept = w.read(SEEN_STUCK).replacen(&format!("{key}\n"), "", 1);
    w.write(SEEN_STUCK, &kept);
}

/// Every Claude session silent as long as the stuck one: Claude's service stalls, not that session (2026-10-19: all sat silent
/// 11:19 to 11:40, and a doctor spent one of three tries). Said once; no doctor until some session moves again
pub fn claude_silent(w: &mut dyn WatchWorld, key: &str, quiet: Timestamp, what: &str) -> bool {
    let said = w.read(CLAUDE_QUIET);
    if !w.claude_at().is_some_and(|at| at <= quiet.as_millisecond() as f64 / 1000.0) {
        if !said.is_empty() {
            w.write(CLAUDE_QUIET, "");
        }
        return false;
    }
    if said.trim() != key {
        w.write(CLAUDE_QUIET, &format!("{key}\n"));
        w.say(&format!("watchdog: Claude is not answering, waiting ({what})"));
    }
    true
}

/// A stage or session stuck: one doctor, which ends the hung process; still stuck after it, the lane restarts
pub fn stuck(w: &mut dyn WatchWorld, l: &Lane, k: &Look) -> bool {
    let Some(s) = stuck_in(l, k) else { return false };
    let key = format!("{} {} {}", l.key, s.stage, s.id);
    if w.read(SEEN_STUCK).lines().any(|had| had == key) {
        return false;
    }
    let named = labels(k.table); // the session's own agy (live beside it), not a review it started
    let agy = Regex::new(r"(?:^|/)agy -p ").expect("a fixed pattern");
    let own_agy = k.table.iter().find(|p| k.tree.contains(&p.pid) && named.contains_key(&p.ppid) && agy.is_match(&p.command));
    if let Some(session) = own_agy.filter(|_| matches!(s.stage, "Build" | "triage")) {
        w.end(&session.pid); // an Antigravity session: no doctor, the runner goes on as Claude
        w.say(&format!("watchdog: {} {} Antigravity session stuck: ended, it goes on as Claude", l.name, s.stage));
        return true;
    }
    let quiet = life_of(&s, k).filter(|life| *life > s.since).unwrap_or(s.since);
    if claude_silent(w, &key, quiet, &format!("{} {}", l.name, s.stage)) {
        return false;
    }
    let had: Vec<String> = w.read(SEEN_STUCK).lines().filter(|line| !line.is_empty()).map(String::from).collect();
    let kept = had[had.len().saturating_sub(20)..].iter().chain([&key]).map(|line| format!("{line}\n")).collect::<String>();
    w.write(SEEN_STUCK, &kept);
    let ran = |at: &Look| hours_minutes(awake(s.since, at.now, at.asleep)); // the Mac's sleep not counted
    let what = format!("{} stuck {} ({})", s.stage, ran(k), usually(s.usual));
    let lock = if k.lock.is_empty() { String::new() } else { format!("The ship lock (state/.ship.lock) is held by {}.\n", k.lock) };
    let task = format!(
        "{name}'s {stage} is stuck: it runs {} awake ({}), no new line or step from it since {}. Its processes (pid · running for · command):\n{}\n{lock}\
         Find the hung one and end it (kill <pid>); still stuck after you, the watchdog restarts {name} (a build being shipped ships first: nothing is lost)",
        ran(k),
        usually(s.usual),
        hm(quiet),
        procs_of(k).join("\n"),
        name = l.name,
        stage = s.stage
    );
    let cure = doctor(w, l, &what, &task);
    if matches!(cure, Cure::Again | Cure::Held) {
        forget(w, &key);
    }
    if cure == Cure::Held {
        return false; // Doctors is paused: the look goes on to the next lane
    }
    let Cure::Done { words, sha } = cure else { return true };
    let now = see_now(w);
    let later = look_at(w, l, &now);
    let same = stuck_in(l, &later).is_some_and(|again| again.stage == s.stage && again.id == s.id); // the same one: still stuck
    let healthy = words.contains(NOT_STUCK) && sha.is_empty(); // its words: not stuck, nothing ended (2026-10-25: a clock change)
    let still = same && !healthy; // a healthy build is left running; the next look decides
    if still {
        restart_lane(w, l, if sha.is_empty() { &s.sha } else { &sha });
    } else {
        forget(w, &key);
    }
    let then = if still { format!("{} restarted", l.name) } else { String::new() };
    w.say(&format!("watchdog: {} {} unstuck (it ran {}): {}", l.name, s.stage, ran(&later), after(&words, &then)));
    true
}
