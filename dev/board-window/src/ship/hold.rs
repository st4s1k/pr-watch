// One step at a time (twin of runner/ts/hold.ts and lockworld.mjs): the ship lock is a folder; whoever made it holds it, its pid
// inside and what it does (<lock>/for: "the bug runner: release v1.154.3"). A holder that is gone lets go. One that waits says
// once in queue.log what for, and nothing more until it has the lock unless another took it meanwhile (the maintainer,
// 2026-10-12, on a runner that waited and said nothing: "would be nice to know why"). While stopping now none is taken: a step
// under way finishes, then the stop ends everything (control/stop.rs). The folder and its two files are real; the rest of the
// world comes in as a `LockWorld`.
use super::lane::Lane;
use crate::control::stop::StopAll;
use crate::progress::lines::Lines;
use std::fs;
use std::path::Path;

pub const LOOK: u64 = 5; // seconds between two tries

/// Who holds the lock and what for ("the bug runner", "release v1.154.3"), and what the one that waits does once it has it
/// ("pushes the park of abc1234")
pub struct Step<'a> {
    pub who: &'a str,
    pub what: &'a str,
    pub next: &'a str,
}

/// What the lock needs besides its folder: state/STOPPED's text, whether a pid runs, the wait between two tries, a queue.log line
pub struct LockWorld<'a> {
    pub stopped: &'a dyn Fn() -> String,
    pub alive: &'a dyn Fn(&str) -> bool,
    pub sleep: &'a dyn Fn(u64),
    pub say: &'a dyn Fn(&str),
}

impl LockWorld<'_> {
    /// A lock's note: "the bug runner: release v1.154.3"
    pub fn note_of(who: &str, what: &str) -> String {
        format!("{who}: {what}")
    }

    /// The holder's step as the one that waits says it: "the bug runner's release v1.154.3"; by its pid when it wrote no note
    fn theirs(note: &str, pid: &str) -> String {
        match note.split_once(": ") {
            Some((who, what)) if !who.is_empty() => format!("{who}'s {what}"),
            _ => format!("the lock's holder (pid {pid})"),
        }
    }

    /// The one that waits, as its line names it: a runner's line is its own (its tag says whose); any other names itself ("a doctor
    /// waits for …"), so no runner's card takes its wait for the runner's
    fn waiter(who: &str) -> String {
        if Lane::is_runner(who) { String::new() } else { format!("{who} ") }
    }

    /// A file in the lock: not written, held all the same
    fn put(lock: &Path, name: &str, text: &str) {
        let _ = fs::write(lock.join(name), format!("{text}\n"));
    }

    fn read(lock: &Path, name: &str) -> String {
        fs::read_to_string(lock.join(name)).unwrap_or_default().trim().to_string()
    }

    /// When the lock was taken ("13:01", the folder's change time), "" when unknown
    fn since(lock: &Path) -> String {
        let at = fs::metadata(lock).and_then(|m| m.modified()).ok().and_then(|t| jiff::Timestamp::try_from(t).ok());
        at.map(Lines::hm).unwrap_or_default()
    }

    /// Returns once `lock` is held for `pid` (the process that holds it: one that died lets go) doing `step`. Its wait is said once
    /// for each holder: a new one that took the lock meanwhile is said too
    pub fn hold(&self, lock: &Path, pid: &str, step: &Step) {
        let mut told = String::new(); // the holder said last
        loop {
            if !StopAll::stops_now(&(self.stopped)()) && fs::create_dir(lock).is_ok() {
                Self::put(lock, "for", &Self::note_of(step.who, step.what)); // before the pid: one that sees the pid finds the note too
                Self::put(lock, "pid", pid);
                if !StopAll::stops_now(&(self.stopped)()) {
                    return;
                }
                let _ = fs::remove_dir_all(lock); // Stop now came this moment: let go again
            }
            let holder = Self::read(lock, "pid");
            if !holder.is_empty() && !(self.alive)(&holder) {
                let _ = fs::remove_dir_all(lock); // its holder is gone
                continue;
            }
            if !holder.is_empty() && holder != told {
                let at = Self::since(lock);
                let at = if at.is_empty() { String::new() } else { format!(" (since {at})") };
                (self.say)(&format!("  {}waits for {}{at}, then {}", Self::waiter(step.who), Self::theirs(&Self::read(lock, "for"), &holder), step.next));
                told = holder;
            }
            (self.sleep)(LOOK);
        }
    }
}
