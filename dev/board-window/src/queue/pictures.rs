use crate::cmds::files;
use crate::Error;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

static PATH: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r#"~/\.pr-watch-dev/mockups/[^\s`'"()\[\],;]+?\.png"#));

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Wait {
    pub title: String,
    pub lane: String,
    pub missing: Vec<String>,
    pub at: String,
    pub agent: bool,
}

pub fn placed(written: &str, home: &Path) -> PathBuf {
    match written.strip_prefix("~/.pr-watch-dev/") {
        Some(rest) => crate::cmds::devhome::DevHome::mac_for(home).join(rest),
        None => home.join(written.strip_prefix("~/").unwrap_or(written)),
    }
}

pub fn first_written(text: &str) -> Option<String> {
    PATH.find(text).map(|m| m.as_str().to_string())
}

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

pub fn drawn(w: &Wait, home: &Path) -> bool {
    !w.missing.is_empty() && w.missing.iter().all(|p| placed(p, home).is_file())
}

pub struct Waits;

impl Waits {
    fn file(state: &Path) -> PathBuf {
        state.join("picture-waits.json")
    }

    pub fn end_file(state: &Path, id: &str) -> PathBuf {
        state.join(format!("picture-{id}.end"))
    }

    pub fn read(state: &Path) -> BTreeMap<String, Wait> {
        fs::read_to_string(Self::file(state))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    pub fn put(state: &Path, id: &str, wait: Wait) -> Result<(), Error> {
        let value = serde_json::to_value(wait)?;
        files::update_record(&Self::file(state), |record| {
            record.insert(id.to_string(), value);
        })
    }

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
