use prw_types::statedir::StateDir;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

const LOCAL_GIT_LIMIT: Duration = Duration::from_secs(60);

use serde_json::{json, Map, Value};

const FILE: &str = "lent.json";
const CONTINUING: [[&str; 3]; 4] = [
    ["git", "rebase", "--continue"],
    ["git", "rebase", "--abort"],
    ["git", "cherry-pick", "--continue"],
    ["git", "cherry-pick", "--abort"],
];

fn is_sha(word: &str) -> bool {
    (7..=40).contains(&word.len())
        && word
            .chars()
            .all(|sign| sign.is_ascii_hexdigit() && !sign.is_uppercase())
}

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
                .map(std::string::ToString::to_string)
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

pub struct Lent<'a> {
    state: &'a StateDir,
}

impl<'a> Lent<'a> {
    pub fn new(state: &'a StateDir) -> Self {
        Self { state }
    }

    fn read(&self) -> std::io::Result<Map<String, Value>> {
        match std::fs::read_to_string(self.state.join(FILE)) {
            Err(why) if why.kind() == std::io::ErrorKind::NotFound => Ok(Map::new()),
            read => read.map(|text| serde_json::from_str(&text).unwrap_or_default()),
        }
    }

    pub fn set(&self, key: &str, folder: &Path, commands: &[Vec<String>]) -> std::io::Result<()> {
        let mut lent = self.read()?;
        if commands.is_empty() {
            lent.remove(key);
        } else {
            lent.insert(key.into(), json!({"folder": folder, "commands": commands}));
        }
        crate::safefile::SafeFile::write(
            &self.state.join(FILE),
            Value::Object(lent).to_string().as_bytes(),
        )
    }

    pub fn allows(&self, folder: &Path, words: &[String]) -> bool {
        let Ok(folder) = prw_types::hostpath::HostPath::canonical(folder) else {
            return false;
        };
        let Ok(lent) = self.read() else {
            return false;
        };
        lent.values().any(|entry| {
            let inside = entry["folder"]
                .as_str()
                .and_then(|parent| prw_types::hostpath::HostPath::canonical(Path::new(parent)).ok())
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

fn branch_with(program: &str, folder: &Path, limit: Duration) -> String {
    let mut command = Command::new(program);
    command
        .arg("-C")
        .arg(folder)
        .args(["symbolic-ref", "--short", "-q", "HEAD"]);
    crate::process::run(command, "git", limit)
        .map(|reply| reply.out.trim().to_string())
        .unwrap_or_default()
}

fn branch(folder: &Path) -> String {
    branch_with("git", folder, LOCAL_GIT_LIMIT)
}

#[cfg(test)]
#[path = "tests/lent.rs"]
mod tests;
