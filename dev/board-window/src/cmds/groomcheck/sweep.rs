// When the model sweeps the queues and what it is told (the queue-groom topic, 2026-11-06): a short list on news, once in
// 24 h, when DECISIONS gained a title or the code check flagged something new; every live item once a week; a refill when a
// lane runs short. None of them has a time of day. This builds the list and the prompt; cmds/groomrun.rs starts the session. Pure: time and the facts come in.
use super::checks::Flag;
use super::world::{Entry, Fate, Place, World};
use crate::cmds::devhome::DevHome;
use crate::program::PROGRAM;
use crate::reader::items::{dots_off, lanes};
use crate::reader::jobclock::{DAY, WEEK};
use std::collections::HashSet;
use std::fmt::Write;
use std::path::Path;

const SHORT: usize = 15; // the most items a daily sweep reads
const LOW: usize = 3; // a lane with fewer queued items than this may be refilled
const REFILLS: usize = 2; // the most refill sweeps in a day

/// What the last sweep saw: when (seconds since 1970), the DECISIONS titles, the flags (as `key`), the refills of the
/// last day and the short lanes it saw (as `short_key`)
#[derive(Default, Debug)]
pub struct Seen {
    pub daily: i64,
    pub full: i64,
    pub decisions: HashSet<String>,
    pub flagged: HashSet<String>,
    pub refills: Vec<i64>,
    pub refill_key: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sweep {
    Daily,
    Weekly,
    Refill,
}

impl Sweep {
    pub fn word(self) -> &'static str {
        match self {
            Sweep::Daily => "daily",
            Sweep::Weekly => "weekly",
            Sweep::Refill => "refill",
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

/// The lanes (not tests) with under 3 queued items while their later or parked holds one, as one word: it changes when
/// such a lane or its later and parked items change or an item is done. None when no lane is short
pub fn short_key(w: &World) -> Option<String> {
    let mut parts = vec![];
    for (folder, _) in lanes().filter(|(f, _)| *f != "tests") {
        let queued = w
            .live
            .iter()
            .filter(|e| e.folder == folder && e.place == Place::Queued)
            .count();
        let mut held: Vec<&str> = w
            .live
            .iter()
            .filter(|e| e.folder == folder && e.place != Place::Queued && e.item.cut.is_none())
            .map(|e| e.item.id.as_str())
            .collect();
        if queued < LOW && !held.is_empty() {
            held.sort_unstable();
            parts.push(format!("{folder}:{}", held.join(",")));
        }
    }
    let done = w
        .fates
        .values()
        .filter(|(_, fate)| *fate == Fate::Done)
        .count();
    (!parts.is_empty()).then(|| hash(&format!("{}|{done}", parts.join(";"))))
}

/// The sweep that is due at `now`: a weekly one when none ran for a week (or ever); else a daily one when DECISIONS gained a
/// title or a flag is new since the last, once in 24 h. Else a refill when a lane is short in a way the last sweep did not
/// see (`short`, from `short_key`), at most twice in a day. No time of day for any of them
pub fn due(
    now: i64,
    seen: &Seen,
    gained: usize,
    fresh: usize,
    short: Option<&str>,
) -> Option<Sweep> {
    if seen.full == 0 || now - seen.full >= WEEK {
        Some(Sweep::Weekly)
    } else if gained + fresh > 0 && now - seen.daily >= DAY {
        Some(Sweep::Daily)
    } else if short.is_some_and(|k| k != seen.refill_key)
        && seen.refills.iter().filter(|&&at| now - at < DAY).count() < REFILLS
    {
        Some(Sweep::Refill)
    } else {
        None
    }
}

fn long_words(s: &str) -> HashSet<String> {
    s.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.len() >= 7)
        .map(str::to_string)
        .collect()
}

/// The items a daily sweep reads: added since the last sweep, flagged anew, or sharing two long words with a new title
pub fn short<'a>(
    w: &'a World,
    since: i64,
    flagged: &HashSet<String>,
    new_titles: &[&String],
    queued_at: impl Fn(&Entry) -> i64,
) -> Vec<&'a Entry> {
    let words: Vec<HashSet<String>> = new_titles.iter().map(|t| long_words(t)).collect();
    let mut out: Vec<&Entry> = w
        .live
        .iter()
        .filter(|e| e.folder != "tests")
        .filter(|e| {
            let mine = long_words(&format!("{} {}", e.item.title, e.text));
            queued_at(e) >= since
                || flagged.contains(&dots_off(&e.item.title))
                || words.iter().any(|t| t.intersection(&mine).count() >= 2)
        })
        .collect();
    out.truncate(SHORT);
    out
}

/// One later or parked item as a line: where it stands, size and kind, age in days, its needs with their fates, why it waits
fn digest(e: &Entry, w: &World, now: i64) -> String {
    let age = e.item.queued_at().map_or("?".to_string(), |at| {
        format!("{}d", (now - at).max(0) / DAY)
    });
    let fate = |n: &String| match w.fates.get(n) {
        Some((_, Fate::Done)) => "done",
        Some((_, Fate::Cut)) => "cut",
        Some((_, Fate::Live)) => "live",
        None => "missing",
    };
    let needs = if e.item.needs.is_empty() {
        "none".to_string()
    } else {
        e.item
            .needs
            .iter()
            .map(|n| format!("{n} ({})", fate(n)))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let why = match (&e.item.parked, &e.item.valuable) {
        (Some(p), _) => format!("parked: {}", p.why),
        (None, Some(v)) => format!("valuable: {v}"),
        (None, None) => "valuable: none".to_string(),
    };
    let line = format!(
        "- {} · {} · {} · {} {} · {age} · needs: {needs} · {why} · {}",
        e.state,
        e.place.word(),
        e.item.title,
        e.item.size.word(),
        e.item.kind.word(),
        e.item.content.first().map_or("", String::as_str)
    );
    line.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Queued items by lane: "queue 3 · bugs 1 · refactor 5 · tools 0 queued"
fn lane_counts(w: &World) -> String {
    let counts: Vec<String> = lanes()
        .filter(|(f, _)| *f != "tests")
        .map(|(folder, state)| {
            format!(
                "{state} {}",
                w.live
                    .iter()
                    .filter(|e| e.folder == folder && e.place == Place::Queued)
                    .count()
            )
        })
        .collect();
    format!("{} queued", counts.join(" · "))
}

/// The sweep's task for the session: the list, what to check, what it may do itself, how to answer
pub fn prompt(
    tools: &Path,
    w: &World,
    now: i64,
    kind: Sweep,
    list: &[&Entry],
    new_titles: &[&String],
    flags: &[Flag],
) -> String {
    let (t, r) = (tools.display(), w.repo.display());
    let home = DevHome::of(tools);
    let home = home.display();
    let g = format!("{t}/{PROGRAM} run groom");
    let mut p = format!(
        "A sweep of the pr-watch queues, {} ones, started by the watchdog; you are that session, nobody is watching. ",
        kind.word()
    );
    p.push_str("The items to read (a queued one: its lane, where it stands, its title and its file; a later or parked one: ");
    let _ = writeln!(p, "its lane, place, title, size and kind, age, needs with their fates, why it waits and its file, under {home}/queue/):");
    for e in list {
        if e.place == Place::Queued {
            let _ = writeln!(
                p,
                "- {} · {} · {} · {}",
                e.state,
                e.place.word(),
                e.item.title,
                e.item.content.first().map_or("", String::as_str)
            );
        } else {
            let _ = writeln!(p, "{}", digest(e, w, now));
        }
    }
    let _ = writeln!(p, "\nLanes now: {}", lane_counts(w));
    if !new_titles.is_empty() {
        p.push_str("\nDecisions added since the last sweep (the titles in DECISIONS.md):\n");
        for t in new_titles {
            let _ = writeln!(p, "- {t}");
        }
    }
    if !flags.is_empty() {
        p.push_str(
            "\nThe code check flagged these (the short list to settle; decide each yourself):\n",
        );
        for f in flags {
            let _ = writeln!(p, "- {} · {}: {}", f.state, f.title, f.why);
        }
    }
    let free = crate::cmds::groomrun::freedom(&t.to_string(), "<list>");
    let (fold, parts) = (
        crate::cmds::groomrun::FOLD_BY_FEATURE,
        crate::cmds::groomrun::FOLD_PARTS,
    );
    let _ = write!(
        p,
        "\nCheck each item against DECISIONS.md (git -C {r} show origin/main:DECISIONS.md, its lines starting \"- **\"; a decision is a file in decisions/, open the ones an item touches) and \
         against every other item: does it still agree with the decisions' meaning, does another item ask the same in other words, \
         is a later item still worth doing, is an item's Needs the real reason it waits. Open an item's file only to decide it. \
         You move items yourself, with {g} (<list> is queue, bugs, refactor or tools). \
         {free} \
         (c) A lane under 3 items: fill it to 5 from later, bugs first, then the runner's order. \
         (d) {fold} {parts} A merged item with a new title: queue-add it ({t}/{PROGRAM} run queue-add <name> <file> --lane <bugs|refactor|tools>, none for queue, --force). \
         One that keeps a part's title: write it into that part with {g} words, as in (e). Then {g} drop <list> each other part \"folded into <the merged title>\". The merged item keeps every part's facts, its Confirmed, Spec and Placed lines, and the oldest Queued line. \
         (e) A path the code check flags as deleted: {g} words <list> \"<title start>\" <file>; the file holds the item's words as its file has them, with no bold title line (title, tag, needs and Confirmed stay); \
         the path becomes the file that does that job now, or goes; the meaning stays. \
         (h) You decide every case yourself and ask nobody; report what you did, never a question. A wrong kind: {g} words, the item's text with the right kind (BUILDING.md's Kinds line). \
         When two decisions disagree, the newer decision wins. A Needs loop is broken by the DECISIONS order. \
         An item held for a reason in the maintainer's words, such as \"not now (the maintainer)\", or a look change with no mockup, stays where it is. What no decision settles stays as it is. \
         Never end your reply while something of yours runs. End with exactly one last line: READY groom, or FAILED groom · <why>."
    );
    p
}

/// The entries of a weekly sweep: every live item but the tests lane's (the tests job's)
pub fn all_live(w: &World) -> Vec<&Entry> {
    w.live.iter().filter(|e| e.folder != "tests").collect()
}

/// The flags a sweep can act on: none of the tests lane's, by the same rule as `all_live`
pub fn actionable(flags: &[Flag]) -> Vec<Flag> {
    let tests: Vec<&str> = lanes()
        .filter(|(f, _)| *f == "tests")
        .map(|(_, state)| state)
        .collect();
    flags
        .iter()
        .filter(|f| !tests.contains(&f.state.as_str()))
        .cloned()
        .collect()
}

/// The later and parked items of every lane but tests: what a refill reads, and what a daily sweep adds to its list
pub fn parked_later(w: &World) -> Vec<&Entry> {
    w.live
        .iter()
        .filter(|e| e.folder != "tests" && e.place != Place::Queued)
        .collect()
}
