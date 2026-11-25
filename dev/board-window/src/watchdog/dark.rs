// The Mac's dark wake counts as sleep (2026-10-14: the lid closed at 03:49; from 04:21 to 07:00 the Mac stayed in dark wake, no
// screen, slow, and both clocks counted it as awake): a look that finds no Graphics in `pmset -g systemstate` adds its awake
// time to state/.mac-dark, at most 5 min. Sleep::note (sleep.rs) writes it and reads it back; the tests job's suite reads it
// too (testsjob/slept.rs). It was runner/ts/darkwake.ts.
use super::sleep::DRIFT;

pub const DARK_FILE: &str = ".mac-dark";
const MOST: i64 = 300; // seconds of dark wake one look adds at most: a longer gap (a doctor ran) was not all dark

/// The dark wake's note: when, the seconds the clocks slept and the seconds of dark wake, both since the Mac started
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dark {
    pub at: i64,
    pub slept: i64,
    pub dark: i64,
}

impl Dark {
    /// The Mac in dark wake: pmset's capabilities line has no Graphics; no such line (pmset failed) is awake
    pub fn in_pmset(systemstate: &str) -> bool {
        let line = systemstate
            .lines()
            .find(|l| l.contains("Capabilities are:"));
        line.is_some_and(|l| {
            !l.split(|c: char| !c.is_alphanumeric() && c != '_')
                .any(|word| word == "Graphics")
        })
    }

    /// The note in the file's text; none when it is no note
    pub fn of(text: &str) -> Option<Dark> {
        let words: Vec<&str> = text.trim().split(' ').collect();
        let [at, slept, dark] = words[..] else {
            return None;
        };
        let whole = |word: &str| {
            word.bytes()
                .all(|b| b.is_ascii_digit())
                .then(|| word.parse::<i64>().ok())
                .flatten()
        };
        Some(Dark {
            at: whole(at)?,
            slept: whole(slept)?,
            dark: whole(dark)?,
        })
    }

    pub fn text(&self) -> String {
        format!("{} {} {}\n", self.at, self.slept, self.dark)
    }

    /// The note after a look at `at`, the clocks' sleep then `slept`; `dark`: the look found the Mac in dark wake. The time since
    /// the last look that the clocks did not sleep is added when dark. A note of another start of the Mac starts at none
    pub fn next(old: Option<Dark>, at: i64, slept: i64, dark: bool) -> Dark {
        let Some(old) = old.filter(|old| old.slept <= slept + DRIFT) else {
            return Dark { at, slept, dark: 0 };
        };
        let awake = at - old.at - (slept - old.slept).max(0);
        Dark {
            at,
            slept: slept.max(old.slept),
            dark: old.dark + if dark { awake.clamp(0, MOST) } else { 0 },
        }
    }
}

#[cfg(test)]
#[path = "tests/dark.rs"]
mod tests;
