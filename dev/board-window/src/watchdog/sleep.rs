// The Mac's sleep, out of a stage's time (on 2026-10-08 the lid was shut 04:34 to 10:56: the watchdog called the tests job's
// suite stuck at "52 min (usually 15 min)", most of it asleep, and spent a doctor on it). At each look the watchdog notes how
// long the Mac has slept since it started (state/.mac-sleep: "<seconds since 1970> <seconds slept>", a line a look, the last
// 24 h); the devboard reads the same file (reader/hang.rs). Its dark wake counts as sleep (dark.rs). It was
// devboard/hooks/reader/sleep.ts and runner/ts/darkwake.ts.
use super::dark::{Dark, DARK_FILE};
use super::WatchWorld;
use crate::reader::hang::{notes, Note};

pub const SLEEP_FILE: &str = ".mac-sleep"; // in state/
const KEEP: i64 = 24 * 3600; // notes of the last 24 h
pub(super) const DRIFT: i64 = 60; // a reading up to 1 min lower is the clock's drift, not a new start of the Mac

/// The Mac's sleep notes
pub struct Sleep;

impl Sleep {
    /// The notes with a new one: those of an older start of the Mac (over 1 min more sleep than now) and those past 24 h go; a
    /// reading a little lower than the last note keeps the last note's sleep; a note between two with the same sleep goes too
    /// (nothing slept there), so a day awake is a few lines
    pub fn noted(old: &[Note], read: Note) -> Vec<Note> {
        let mut kept: Vec<Note> = old
            .iter()
            .filter(|n| n.at < read.at && n.at > read.at - KEEP && n.slept <= read.slept + DRIFT)
            .copied()
            .collect();
        let now = Note {
            at: read.at,
            slept: read.slept.max(kept.last().map_or(0, |n| n.slept)),
        };
        if let [.., a, b] = kept[..] {
            if a.slept == b.slept && b.slept == now.slept {
                kept.pop();
            }
        }
        kept.push(now);
        kept
    }

    /// The notes as the file's text
    pub fn text(list: &[Note]) -> String {
        list.iter()
            .map(|n| format!("{} {}\n", n.at, n.slept))
            .collect()
    }

    /// The Mac's sleep, noted now (state/.mac-sleep), its dark wake counted as sleep (state/.mac-dark): its notes, the newest now;
    /// the notes as they were when the reading failed
    pub fn note(w: &mut dyn WatchWorld) -> Vec<Note> {
        let old = notes(&w.read(SLEEP_FILE));
        let Some(slept) = w.asleep() else { return old };
        let (now, is_dark) = (w.seconds(), w.dark());
        let dark = Dark::next(Dark::of(&w.read(DARK_FILE)), now, slept, is_dark);
        w.write(DARK_FILE, &dark.text());
        let asleep = Sleep::noted(
            &old,
            Note {
                at: now,
                slept: slept + dark.dark,
            },
        );
        w.write(SLEEP_FILE, &Sleep::text(&asleep));
        asleep
    }
}

#[cfg(test)]
#[path = "tests/sleep.rs"]
mod tests;
