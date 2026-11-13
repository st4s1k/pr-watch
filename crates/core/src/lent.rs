//! What a handed change lends the PR's sessions: a change that names `git rebase --onto <sha> <sha>` or `git
//! cherry-pick <sha>` lets the sessions run that command, and its `--continue` and `--abort`, in the PR's worktree.
//! The lending is one file, `<state dir>/lent.json` (`{PR: {"folder", "commands": [[word]]}}`), which the guard reads
//! at each call, so a session started before the hand, or after it, holds the grant at once.
//!
//! Why: on 2026-10-19 PR Watch handed a rebase onto a new head, and the session was refused `git rebase --onto`: a
//! hand added no grant. It read the hand as PR Watch's job and sat idle for an hour.
#![allow(clippy::disallowed_methods)] // core owns the outside world
use crate::statedir::StateDir;
use std::path::Path;
use std::process::Command;

use serde_json::{json, Map, Value};

const FILE: &str = "lent.json";
const CONTINUING: [[&str; 3]; 4] = [
    ["git", "rebase", "--continue"],
    ["git", "rebase", "--abort"],
    ["git", "cherry-pick", "--continue"],
    ["git", "cherry-pick", "--abort"],
];

/// A commit id, short or full.
fn is_sha(word: &str) -> bool {
    (7..=40).contains(&word.len())
        && word
            .chars()
            .all(|sign| sign.is_ascii_hexdigit() && !sign.is_uppercase())
}

/// The commands the change `what` asks for, as words: each rebase and cherry-pick it names, then `--continue` and
/// `--abort` of each kind it names.
pub fn wanted(what: &str) -> Vec<Vec<String>> {
    let words: Vec<&str> = what
        .split_whitespace()
        .map(|word| word.trim_end_matches(|sign: char| !sign.is_ascii_alphanumeric()))
        .collect();
    let mut found: Vec<Vec<String>> = Vec::new();
    for at in 0..words.len() {
        let rest = &words[at..];
        let command: Option<Vec<&str>> = match rest {
            ["git", "rebase", "--onto", base, from, ..] if is_sha(base) && is_sha(from) => {
                Some(vec!["git", "rebase", "--onto", base, from])
            }
            ["git", "cherry-pick", sha, ..] if is_sha(sha) => Some(vec!["git", "cherry-pick", sha]),
            _ => None,
        };
        if let Some(command) = command {
            found.push(command.into_iter().map(String::from).collect());
        }
    }
    let kinds: Vec<String> = found.iter().map(|words| words[1].clone()).collect();
    let more = CONTINUING
        .iter()
        .filter(|words| kinds.iter().any(|kind| kind == words[1]))
        .map(|words| {
            words
                .iter()
                .map(|word| word.to_string())
                .collect::<Vec<_>>()
        });
    let mut all = found.clone();
    all.extend(more);
    let mut unique: Vec<Vec<String>> = Vec::new();
    for words in all {
        if !unique.contains(&words) {
            unique.push(words);
        }
    }
    unique
}

/// The lending file of a state folder.
pub struct Lent<'a> {
    state: &'a StateDir,
}

impl<'a> Lent<'a> {
    pub fn new(state: &'a StateDir) -> Self {
        Self { state }
    }

    fn read(&self) -> Map<String, Value> {
        std::fs::read_to_string(self.state.join(FILE))
            .ok()
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
            .and_then(|value| value.as_object().cloned())
            .unwrap_or_default()
    }

    /// Lends `commands` in `folder` to the sessions of the PR `key`, whatever it lent before; none takes the lending away.
    pub fn set(&self, key: &str, folder: &Path, commands: &[Vec<String>]) -> std::io::Result<()> {
        let mut lent = self.read();
        if commands.is_empty() {
            lent.remove(key);
        } else {
            lent.insert(key.into(), json!({"folder": folder, "commands": commands}));
        }
        std::fs::create_dir_all(self.state)?;
        let part = self.state.join(format!("{FILE}.part"));
        std::fs::write(&part, Value::Object(lent).to_string())?;
        std::fs::rename(part, self.state.join(FILE))
    }

    /// True when `words` (a git command without its `-C folder`), run in `folder`, is lent: the words of a lent command, each
    /// commit id matched by prefix (7 signs or more), a lent rebase with the folder's own branch as one more word at its end.
    pub fn allows(&self, folder: &Path, words: &[String]) -> bool {
        let Ok(folder) = folder.canonicalize() else {
            return false;
        };
        self.read().values().any(|entry| {
            let inside = entry["folder"]
                .as_str()
                .and_then(|parent| Path::new(parent).canonicalize().ok())
                .is_some_and(|parent| folder.starts_with(parent));
            inside
                && entry["commands"].as_array().is_some_and(|commands| {
                    commands.iter().any(|lent| {
                        let lent: Vec<&str> = lent
                            .as_array()
                            .map_or(vec![], |all| all.iter().filter_map(Value::as_str).collect());
                        same(&lent, words, &folder)
                    })
                })
        })
    }
}

fn same(lent: &[&str], asked: &[String], folder: &Path) -> bool {
    let mut asked = asked;
    if lent.starts_with(&["git", "rebase"]) && asked.len() == lent.len() + 1 {
        if asked.last().map(String::as_str) != Some(branch(folder).as_str()) {
            return false;
        }
        asked = &asked[..asked.len() - 1];
    }
    asked.len() == lent.len()
        && lent.iter().zip(asked).all(|(lent, asked)| {
            if is_sha(lent) && is_sha(asked) {
                lent.starts_with(asked.as_str()) || asked.starts_with(lent)
            } else {
                lent == asked
            }
        })
}

/// The branch the folder has checked out ("" when none).
fn branch(folder: &Path) -> String {
    Command::new("git")
        .arg("-C")
        .arg(folder)
        .args(["symbolic-ref", "--short", "-q", "HEAD"])
        .output()
        .map(|done| String::from_utf8_lossy(&done.stdout).trim().to_string())
        .unwrap_or_default()
}
