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
    let at = line.get(..5).filter(|t| {
        t.bytes().enumerate().all(|(i, c)| {
            if i == 2 {
                c == b':'
            } else {
                c.is_ascii_digit()
            }
        })
    })?;
    let rest = line[5..].strip_prefix(' ')?;
    let (kind, what) = rest
        .split_once(' ')
        .map_or((rest, ""), |(kind, what)| (kind, what.trim()));
    let what = if what.contains('/') && !what.contains(' ') {
        what.rsplit('/').next().unwrap_or(what)
    } else {
        what
    };
    Some((
        at,
        [kind, what]
            .iter()
            .filter(|w| !w.is_empty())
            .copied()
            .collect::<Vec<_>>()
            .join(" "),
    ))
}

/// The newest step of <answer>.live (`live`): its time ("HH:MM"), its words and when the file last changed (seconds since
/// 1970); ("", "", none) when it has no step
pub(super) fn read(kept: &mut Kept, live: &Path) -> (String, String, Option<i64>) {
    let text = kept.read(live).unwrap_or_default();
    let Some((at, words)) = text.lines().rev().find_map(said) else {
        return Default::default();
    };
    let changed = std::fs::metadata(live)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok());
    (at.to_string(), words, changed.map(|d| d.as_secs() as i64))
}

#[cfg(test)]
#[path = "tests/laststep.rs"]
mod tests;
