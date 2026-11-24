// The picture paths an item's text names, and the wait record of a picked item whose picture is gone
// (state/picture-waits.json). A bare file name is no picture path. The record stays until the maintainer says yes
// (`queuedir picture-yes`), even after the mockup session draws the file again.
use crate::cmds::files;
use crate::Error;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

static PATH: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"~/\.pr-watch-dev/mockups/[^\s`'"()\[\],;]+?\.png"#).expect("a fixed pattern"));

/// One item that waits for its picture to be drawn again and confirmed
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Wait {
    pub title: String,
    pub lane: String,
    pub missing: Vec<String>,
    pub at: String,
    pub agent: bool,
}

fn placed(written: &str, home: &Path) -> PathBuf {
    match written.strip_prefix("~/.pr-watch-dev/") {
        Some(rest) => crate::cmds::devhome::DevHome::mac_for(home).join(rest),
        None => home.join(written.strip_prefix("~/").unwrap_or(written)),
    }
}

/// Each `~/.pr-watch-dev/mockups/<...>.png` in `text`, as written and with `~` replaced by `home`, once each in order
pub fn named(text: &str, home: &Path) -> Vec<(String, PathBuf)> {
    let mut out: Vec<(String, PathBuf)> = vec![];
    for m in PATH.find_iter(text) {
        let written = m.as_str();
        if !out.iter().any(|(w, _)| w == written) {
            out.push((written.to_string(), placed(written, home)));
        }
    }
    out
}

/// Whether every path the wait record lists is a file again under `home`
pub fn drawn(w: &Wait, home: &Path) -> bool {
    !w.missing.is_empty()
        && w.missing
            .iter()
            .all(|p| placed(p, home).is_file())
}

/// The `state/picture-waits.json` table: `{ "<id>": Wait }`
pub struct Waits;

impl Waits {
    fn file(state: &Path) -> PathBuf {
        state.join("picture-waits.json")
    }

    /// The file the mockup session writes its end to (the session's own end file): there when it has ended
    pub fn end_file(state: &Path, id: &str) -> PathBuf {
        state.join(format!("picture-{id}.end"))
    }

    /// The wait records in `state/picture-waits.json`; empty when the file is not there or is not a table of records
    pub fn read(state: &Path) -> BTreeMap<String, Wait> {
        fs::read_to_string(Self::file(state))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    /// Writes `wait` under `id` in `state/picture-waits.json`
    pub fn put(state: &Path, id: &str, wait: Wait) -> Result<(), Error> {
        let value = serde_json::to_value(wait).expect("a Wait serializes");
        files::update_record(&Self::file(state), |record| {
            record.insert(id.to_string(), value);
        })
    }

    /// Removes `id` from `state/picture-waits.json`
    pub fn drop(state: &Path, id: &str) -> Result<(), Error> {
        let file = Self::file(state);
        if !file.exists() {
            return Ok(());
        }
        files::update_record(&file, |record| {
            record.remove(id);
        })
    }
}

#[cfg(test)]
#[path = "tests/pictures.rs"]
mod tests;
