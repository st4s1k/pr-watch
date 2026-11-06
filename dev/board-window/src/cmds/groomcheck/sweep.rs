// When the model sweeps the queues and what it is told (the queue-groom topic, 2026-11-06): a short list once a day, when
// DECISIONS gained a title or the code check flagged something new; every live item once a week. This builds the list and
// the prompt; runner/ts/groom.ts starts the session. Pure: time and the facts come in.
use super::checks::Flag;
use super::world::{Entry, World};
use crate::reader::items::dots_off;
use std::collections::HashSet;
use std::fmt::Write;
use std::path::Path;

pub const DAY: i64 = 86_400;
pub const WEEK: i64 = 7 * DAY;
const SHORT: usize = 15; // the most items a daily sweep reads

/// What the last sweep saw: when (seconds since 1970), the DECISIONS titles and the flags (as `key`)
#[derive(Default, Debug)]
pub struct Seen {
    pub daily: i64,
    pub full: i64,
    pub decisions: HashSet<String>,
    pub flagged: HashSet<String>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sweep {
    Daily,
    Weekly,
}

impl Sweep {
    pub fn word(self) -> &'static str {
        match self {
            Sweep::Daily => "daily",
            Sweep::Weekly => "weekly",
        }
    }
}

/// FNV-1a of a text, in hex: the same on every run (a title kept in the state file is this)
pub fn hash(s: &str) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.bytes() {
        h = (h ^ u64::from(b)).wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}")
}

pub fn key(f: &Flag) -> String {
    format!("{}|{}|{}", f.state, f.title, f.why)
}

/// The sweep that is due at `now`: a weekly one when none ran for a week (or ever); else a daily one when a day went by
/// and DECISIONS gained a title or a flag is new since the last
pub fn due(now: i64, seen: &Seen, gained: usize, fresh: usize) -> Option<Sweep> {
    if seen.full == 0 || now - seen.full >= WEEK {
        Some(Sweep::Weekly)
    } else if now - seen.daily >= DAY && gained + fresh > 0 {
        Some(Sweep::Daily)
    } else {
        None
    }
}

fn long_words(s: &str) -> HashSet<String> {
    s.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| w.len() >= 7).map(str::to_string).collect()
}

/// The items a daily sweep reads: added since the last sweep, flagged anew, or sharing two long words with a new title
pub fn short<'a>(w: &'a World, since: i64, flagged: &HashSet<String>, new_titles: &[&String], queued_at: impl Fn(&Entry) -> i64) -> Vec<&'a Entry> {
    let words: Vec<HashSet<String>> = new_titles.iter().map(|t| long_words(t)).collect();
    let mut out: Vec<&Entry> = w.live.iter().filter(|e| e.folder != "tests").filter(|e| {
        let mine = long_words(&format!("{} {}", e.item.title, e.text));
        queued_at(e) >= since || flagged.contains(&dots_off(&e.item.title)) || words.iter().any(|t| t.intersection(&mine).count() >= 2)
    }).collect();
    out.truncate(SHORT);
    out
}

/// The sweep's task for the session: the list, what to check, how to answer
pub fn prompt(tools: &Path, repo: &Path, kind: Sweep, list: &[&Entry], new_titles: &[&String], flags: &[Flag]) -> String {
    let (t, r) = (tools.display(), repo.display());
    let mut p = format!(
        "A sweep of the pr-watch queues, {} ones, started by the watchdog; you are that session, nobody is watching. ",
        kind.word()
    );
    p.push_str("The items to read (one line each: its lane, where it stands, its title and its file under ");
    let _ = writeln!(p, "{t}/queue/):");
    for e in list {
        let _ = writeln!(p, "- {} · {} · {} · {}", e.state, e.place.word(), e.item.title, e.item.content.first().map_or("", String::as_str));
    }
    if !new_titles.is_empty() {
        p.push_str("\nDecisions added since the last sweep (the titles in DECISIONS.md):\n");
        for t in new_titles {
            let _ = writeln!(p, "- {t}");
        }
    }
    if !flags.is_empty() {
        p.push_str("\nThe code check flagged these already (they are on the board as questions; do not ask again):\n");
        for f in flags {
            let _ = writeln!(p, "- {} · {}: {}", f.state, f.title, f.why);
        }
    }
    let _ = write!(
        p,
        "\nCheck each item against DECISIONS.md (git -C {r} show origin/main:DECISIONS.md, its lines starting \"- **\") and \
         against every other item: does it still agree with the decisions' meaning, does another item ask the same in other words, \
         is a later item still worth doing, is an item's Needs the real reason it waits. Shipped or duplicated and proven \
         (git -C {r} log --oneline -300, grep the code): {t}/run-queue.sh groom drop <queue|bugs|rust|tools> \"<title start>\" \
         \"<the proof in a few words>\" , for a queued item only. Anything else, and every parked or later item: {t}/run-queue.sh groom ask \
         <queue|bugs|rust|tools> \"<title start>\" \"<the decision or the item, in a few words>\"; the maintainer answers it. \
         Leave everything else as it is: never reorder, never change an item's words, never touch code, commit or push. \
         Never end your reply while something of yours runs. End with exactly one last line: READY groom, or FAILED groom · <why>."
    );
    p
}

/// The entries of a weekly sweep: every live item but the tests lane's (the tests job's)
pub fn all_live(w: &World) -> Vec<&Entry> {
    w.live.iter().filter(|e| e.folder != "tests").collect()
}
