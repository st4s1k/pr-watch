use super::Kept;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::time::UNIX_EPOCH;

pub const QUIET: u64 = 5 * 60;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct LastStep {
    pub words: String,
    pub age: u64,
}

impl LastStep {
    pub fn line(&self) -> (String, bool) {
        match self.age {
            age if age >= QUIET => (format!("quiet {} min · {}", age / 60, self.words), true),
            age if age >= 60 => (format!("{} · {} min ago", self.words, age / 60), false),
            age => (format!("{} · {age} s ago", self.words), false),
        }
    }
}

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

pub(super) fn read(kept: &mut Kept, live: &Path) -> (String, String, Option<i64>) {
    let text = kept.read(live).unwrap_or_default();
    let Some((at, words)) = text.lines().rev().find_map(said) else {
        return Default::default();
    };
    let changed = std::fs::metadata(live)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok());
    (
        at.to_string(),
        words,
        changed.map(|d| d.as_secs().cast_signed()),
    )
}

#[cfg(test)]
#[path = "tests/laststep.rs"]
mod tests;
