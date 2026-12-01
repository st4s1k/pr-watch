use super::dark::{Dark, DARK_FILE};
use super::WatchWorld;
use crate::reader::hang::{notes, Note};
use std::fmt::Write as _;

pub const SLEEP_FILE: &str = ".mac-sleep";
const KEEP: i64 = 24 * 3600;
pub(super) const DRIFT: i64 = 60;

pub struct Sleep;

impl Sleep {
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

    pub fn text(list: &[Note]) -> String {
        list.iter().fold(String::new(), |mut out, n| {
            let _ = writeln!(out, "{} {}", n.at, n.slept);
            out
        })
    }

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
