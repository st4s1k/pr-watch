// A runner session's last step, the sign of life under the Tools In flight's Build: its words and how long ago it came. `live`
// writes one line per step in <answer>.live ("15:54 read   pr-watch/dev/a/items.rs"), with minutes only, so the step's age
// comes from the file's change time. After 5 minutes with no step the line counts the quiet, in amber. Rust only.
use super::Kept;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::time::UNIX_EPOCH;

/// With no step for this long the build is quiet, seconds
pub const QUIET: u64 = 5 * 60;

/// A build session's last step: its words ("read items.rs") and how long ago it came, seconds
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct LastStep {
    pub words: String,
    pub age: u64,
}

impl LastStep {
    /// The line under Build, and whether it is quiet (amber): "read items.rs · 20 s ago", "read items.rs · 3 min ago", and from
    /// 5 minutes "quiet 7 min · read items.rs"
    pub fn line(&self) -> (String, bool) {
        match self.age {
            age if age >= QUIET => (format!("quiet {} min · {}", age / 60, self.words), true),
            age if age >= 60 => (format!("{} · {} min ago", self.words, age / 60), false),
            age => (format!("{} · {age} s ago", self.words), false),
        }
    }
}

/// A step line's time and words: ("15:54", "read items.rs") for "15:54 read   pr-watch/dev/a/items.rs"; a file is named by
/// its last part, any other step keeps its words; none for a line that starts with no time
fn said(line: &str) -> Option<(&str, String)> {
    let at = line.get(..5).filter(|t| t.bytes().enumerate().all(|(i, c)| if i == 2 { c == b':' } else { c.is_ascii_digit() }))?;
    let rest = line[5..].strip_prefix(' ')?;
    let (kind, what) = rest.split_once(' ').map_or((rest, ""), |(kind, what)| (kind, what.trim()));
    let what = if what.contains('/') && !what.contains(' ') { what.rsplit('/').next().unwrap_or(what) } else { what };
    Some((at, [kind, what].iter().filter(|w| !w.is_empty()).copied().collect::<Vec<_>>().join(" ")))
}

/// The newest step of <answer>.live (`live`): its time ("HH:MM"), its words and when the file last changed (seconds since
/// 1970); ("", "", none) when it has no step
pub(super) fn read(kept: &mut Kept, live: &Path) -> (String, String, Option<i64>) {
    let text = kept.read(live).unwrap_or_default();
    let Some((at, words)) = text.lines().rev().find_map(said) else { return Default::default() };
    let changed = std::fs::metadata(live).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok());
    (at.to_string(), words, changed.map(|d| d.as_secs() as i64))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_line_gives_its_time_and_its_short_words() {
        assert_eq!(said("15:54 read   pr-watch/dev/a/items.rs"), Some(("15:54", "read items.rs".to_string())));
        assert_eq!(said("15:55 run    the tests of the oak"), Some(("15:55", "run the tests of the oak".to_string())));
        assert_eq!(said("15:56 note   I will fix a/b now"), Some(("15:56", "note I will fix a/b now".to_string())));
        assert_eq!(said("              ok"), None, "a line under a step is no step");
        assert_eq!(said("75:10x read a"), None);
    }

    #[test]
    fn the_line_counts_the_quiet_from_five_minutes() {
        let line = |age| LastStep { words: "read items.rs".into(), age }.line();
        assert_eq!(line(20), ("read items.rs · 20 s ago".to_string(), false));
        assert_eq!(line(4 * 60 + 59), ("read items.rs · 4 min ago".to_string(), false), "not at 4 minutes");
        assert_eq!(line(5 * 60), ("quiet 5 min · read items.rs".to_string(), true), "amber at 5 minutes");
        assert_eq!(line(7 * 60 + 30), ("quiet 7 min · read items.rs".to_string(), true));
    }
}
