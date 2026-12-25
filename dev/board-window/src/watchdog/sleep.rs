use super::clock::Clock;
use super::dark::{Dark, DARK_FILE};
use super::health::Health;
use super::state::WatchState;
use crate::reader::hang::{notes, Note};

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
            out.push_str(&n.at.to_string());
            out.push(' ');
            out.push_str(&n.slept.to_string());
            out.push('\n');
            out
        })
    }

    pub fn note(clock: &dyn Clock, state: &dyn WatchState, health: &dyn Health) -> Vec<Note> {
        let old = notes(&state.read(SLEEP_FILE));
        let Some(slept) = health.asleep() else {
            return old;
        };
        let (now, is_dark) = (clock.seconds(), health.dark());
        let dark = Dark::next(Dark::of(&state.read(DARK_FILE)), now, slept, is_dark);
        state.write(DARK_FILE, &dark.text());
        let asleep = Sleep::noted(
            &old,
            Note {
                at: now,
                slept: slept + dark.dark,
            },
        );
        state.write(SLEEP_FILE, &Sleep::text(&asleep));
        asleep
    }
}
