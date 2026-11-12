// The Mac's sleep, out of a stage's time (on 2026-10-08 the lid was shut 04:34 to 10:56: the watchdog called the tests job's
// suite stuck at "52 min (usually 15 min)", most of it asleep, and spent a doctor on it). At each look the watchdog notes how
// long the Mac has slept since it started (state/.mac-sleep: "<seconds since 1970> <seconds slept>", a line a look, the last
// 24 h); the devboard reads the same file (reader/hang.rs). Its dark wake counts as sleep (2026-10-14: the lid closed at 03:49;
// from 04:21 to 07:00 the Mac stayed in dark wake, no screen, slow, and both clocks counted it as awake): a look that finds no
// Graphics in `pmset -g systemstate` adds its awake time to state/.mac-dark, at most 5 min. And when each process was first
// seen (state/.watchdog-pids): a new one is a sign of life. It was devboard/hooks/reader/sleep.ts, which only its tests read
// now, and runner/ts/darkwake.ts, which is gone.
use super::WatchWorld;
use crate::reader::hang::{notes, Note};
use std::collections::{BTreeMap, HashMap};

pub const SLEEP_FILE: &str = ".mac-sleep"; // in state/
pub const DARK_FILE: &str = ".mac-dark";
const PIDS_FILE: &str = ".watchdog-pids";
const KEEP: i64 = 24 * 3600; // notes of the last 24 h
const DRIFT: i64 = 60; // a reading up to 1 min lower is the clock's drift, not a new start of the Mac
const MOST: i64 = 300; // seconds of dark wake one look adds at most: a longer gap (a doctor ran) was not all dark

/// The notes with a new one: those of an older start of the Mac (over 1 min more sleep than now) and those past 24 h go; a
/// reading a little lower than the last note keeps the last note's sleep; a note between two with the same sleep goes too
/// (nothing slept there), so a day awake is a few lines
pub fn noted(old: &[Note], read: Note) -> Vec<Note> {
    let mut kept: Vec<Note> = old.iter().filter(|n| n.at < read.at && n.at > read.at - KEEP && n.slept <= read.slept + DRIFT).copied().collect();
    let now = Note { at: read.at, slept: read.slept.max(kept.last().map_or(0, |n| n.slept)) };
    if let [.., a, b] = kept[..] {
        if a.slept == b.slept && b.slept == now.slept {
            kept.pop();
        }
    }
    kept.push(now);
    kept
}

/// The notes as the file's text
pub fn note_text(list: &[Note]) -> String {
    list.iter().map(|n| format!("{} {}\n", n.at, n.slept)).collect()
}

/// The dark wake's note: when, the seconds the clocks slept and the seconds of dark wake, both since the Mac started
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dark {
    pub at: i64,
    pub slept: i64,
    pub dark: i64,
}

/// The Mac in dark wake: pmset's capabilities line has no Graphics; no such line (pmset failed) is awake
pub fn dark_in(systemstate: &str) -> bool {
    let line = systemstate.lines().find(|l| l.contains("Capabilities are:"));
    line.is_some_and(|l| !l.split(|c: char| !c.is_alphanumeric() && c != '_').any(|word| word == "Graphics"))
}

/// The note in the file's text; none when it is no note
pub fn dark_of(text: &str) -> Option<Dark> {
    let words: Vec<&str> = text.trim().split(' ').collect();
    let [at, slept, dark] = words[..] else { return None };
    let whole = |word: &str| word.bytes().all(|b| b.is_ascii_digit()).then(|| word.parse::<i64>().ok()).flatten();
    Some(Dark { at: whole(at)?, slept: whole(slept)?, dark: whole(dark)? })
}

pub fn dark_text(d: &Dark) -> String {
    format!("{} {} {}\n", d.at, d.slept, d.dark)
}

/// The note after a look at `at`, the clocks' sleep then `slept`; `dark`: the look found the Mac in dark wake. The time since
/// the last look that the clocks did not sleep is added when dark. A note of another start of the Mac starts at none
pub fn dark_next(old: Option<Dark>, at: i64, slept: i64, dark: bool) -> Dark {
    let Some(old) = old.filter(|old| old.slept <= slept + DRIFT) else { return Dark { at, slept, dark: 0 } };
    let awake = at - old.at - (slept - old.slept).max(0);
    Dark { at, slept: slept.max(old.slept), dark: old.dark + if dark { awake.clamp(0, MOST) } else { 0 } }
}

/// The Mac's sleep, noted now (state/.mac-sleep), its dark wake counted as sleep (state/.mac-dark): its notes, the newest now;
/// the notes as they were when the reading failed
pub fn note_sleep(w: &mut dyn WatchWorld) -> Vec<Note> {
    let old = notes(&w.read(SLEEP_FILE));
    let Some(slept) = w.asleep() else { return old };
    let (now, is_dark) = (w.seconds(), w.dark());
    let dark = dark_next(dark_of(&w.read(DARK_FILE)), now, slept, is_dark);
    w.write(DARK_FILE, &dark_text(&dark));
    let asleep = noted(&old, Note { at: now, slept: slept + dark.dark });
    w.write(SLEEP_FILE, &note_text(&asleep));
    asleep
}

/// When each process was first seen, kept in state/.watchdog-pids ("<pid> <seconds>"). With no earlier look all are old (0),
/// none new
pub fn see_pids(w: &mut dyn WatchWorld, pids: &[String]) -> HashMap<String, i64> {
    let text = w.read(PIDS_FILE);
    let old: HashMap<&str, i64> = text.lines().filter_map(|l| l.split_once(' ')).filter_map(|(pid, at)| Some((pid, at.parse().ok()?))).collect();
    let first = if old.is_empty() { 0 } else { w.seconds() };
    let now: BTreeMap<&String, i64> = pids.iter().map(|pid| (pid, old.get(pid.as_str()).copied().unwrap_or(first))).collect();
    w.write(PIDS_FILE, &now.iter().map(|(pid, at)| format!("{pid} {at}\n")).collect::<String>());
    now.into_iter().map(|(pid, at)| (pid.clone(), at)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const AWAKE: &str = "Current System Capabilities are: CPU Graphics Audio Network\nCurrent Power State: 4\n";
    const DARK: &str = "Current System Capabilities are: CPU Disk Network\nCurrent Power State: 4\n";

    fn note(at: i64, slept: i64) -> Note {
        Note { at, slept }
    }

    #[test]
    fn a_new_note_drops_an_older_start_of_the_mac_and_a_middle_one_with_no_sleep() {
        let day = 1_800_000_000;
        assert_eq!(noted(&[], note(day, 600)), [note(day, 600)]);
        assert_eq!(noted(&[note(day - 120, 600), note(day - 60, 600)], note(day, 600)), [note(day - 120, 600), note(day, 600)], "nothing slept between them");
        assert_eq!(noted(&[note(day - 120, 600), note(day - 60, 600)], note(day, 900)), [note(day - 120, 600), note(day - 60, 600), note(day, 900)]);
        assert_eq!(noted(&[note(day - 60, 6000)], note(day, 100)), [note(day, 100)], "the Mac started anew");
        assert_eq!(noted(&[note(day - 60, 600)], note(day, 570)), [note(day - 60, 600), note(day, 600)], "a little lower is drift");
        assert_eq!(noted(&[note(day - 25 * 3600, 0), note(day - 60, 0)], note(day, 0)), [note(day - 60, 0), note(day, 0)], "past 24 h");
        assert_eq!(note_text(&[note(day - 60, 0), note(day, 30)]), format!("{} 0\n{day} 30\n", day - 60));
    }

    #[test]
    fn dark_wake_is_a_pmset_line_with_no_graphics() {
        assert!(dark_in(DARK));
        assert!(!dark_in(AWAKE));
        assert!(!dark_in(""), "pmset failed: awake, as before");
    }

    #[test]
    fn a_look_in_dark_wake_adds_its_awake_time_at_most_5_min() {
        let old = Some(Dark { at: 1000, slept: 600, dark: 120 });
        assert_eq!(dark_next(old, 1060, 600, true), Dark { at: 1060, slept: 600, dark: 180 });
        assert_eq!(dark_next(old, 1060, 600, false), Dark { at: 1060, slept: 600, dark: 120 });
        assert_eq!(dark_next(old, 1100, 640, true), Dark { at: 1100, slept: 640, dark: 180 }, "40 s of it slept already");
        assert_eq!(dark_next(old, 4600, 600, true), Dark { at: 4600, slept: 600, dark: 420 }, "a doctor ran in that hour");
        assert_eq!(dark_next(old, 990, 600, true), Dark { at: 990, slept: 600, dark: 120 }, "the clock went back");
        assert_eq!(dark_next(None, 1060, 600, true), Dark { at: 1060, slept: 600, dark: 0 }, "the first look");
    }

    #[test]
    fn a_new_start_of_the_mac_starts_at_no_dark_wake_and_a_little_lower_is_drift() {
        let old = Some(Dark { at: 1000, slept: 6000, dark: 900 });
        assert_eq!(dark_next(old, 1060, 100, true), Dark { at: 1060, slept: 100, dark: 0 });
        assert_eq!(dark_next(old, 1060, 5950, true), Dark { at: 1060, slept: 6000, dark: 960 });
    }

    #[test]
    fn the_notes_text_is_read_back_and_a_bad_line_is_none() {
        let d = Dark { at: 1_800_000_000, slept: 600, dark: 2880 };
        assert_eq!(dark_text(&d), "1800000000 600 2880\n");
        assert_eq!(dark_of(&dark_text(&d)), Some(d));
        assert_eq!((dark_of("x 1 2"), dark_of("")), (None, None));
    }
}
