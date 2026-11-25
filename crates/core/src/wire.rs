//! One parser for words and flags, and how a word answers. Exit 0 is the answer, 1 is refused with one line,
//! 2 is a usage error or a broken thing with one line on stderr. A `--json` answer carries `"version"`, pinned by a
//! test: it is PR Watch's public interface.
use std::process::ExitCode;

use serde_json::{Map, Value};

use crate::prkey::NotAKey;

/// The version every `--json` answer carries.
pub const VERSION: u32 = 1;

/// Flags that take the next token as their value.
const VALUED: [&str; 56] = [
    "--after",
    "--again",
    "--base",
    "--body-file",
    "--comment",
    "--blocks",
    "--by",
    "--detail",
    "--diff",
    "--fix",
    "--file",
    "--finding",
    "--folder",
    "--for",
    "--head",
    "--host",
    "--input",
    "--job",
    "--kind",
    "--last",
    "--labels",
    "--like",
    "--link",
    "--message-file",
    "--new",
    "--note",
    "--old",
    "--on",
    "--parent",
    "--pr",
    "--project",
    "--recommended",
    "--reopen",
    "--relaunched",
    "--relates",
    "--reply",
    "--reply-to",
    "--repo",
    "--since",
    "--size",
    "--skip",
    "--source",
    "--started",
    "--state-dir",
    "--step",
    "--ticket",
    "--title",
    "--type",
    "--undo",
    "--update",
    "--verdict",
    "--version",
    "--waiting",
    "--waits",
    "--what",
    "--why",
];
const PLAIN: [&str; 34] = [
    "--app",
    "--ask",
    "--always",
    "--none",
    "--drop",
    // parsed only so the old `prw reply --description` and `--no-code` get their one-line refusal
    "--description",
    "--no-code",
    "--auto",
    "--help",
    "--clear",
    "--comments",
    "--dry-run",
    "--remove",
    "--mark",
    "--no-desc",
    "--full",
    "--no-mark",
    "--story",
    "--json",
    "--once",
    "--restarted",
    "--all",
    "--install",
    "--watched-only",
    "--follow",
    "--check",
    "--force",
    "--keep",
    "--leave-app",
    "--old-files",
    "--session-list",
    "--skills",
    "--switch",
    "--ticket-workflow",
];

/// A call that ends without an answer: the exit code and the one line for stderr.
#[derive(Debug, PartialEq, Eq)]
pub struct Failure {
    pub code: u8,
    pub line: String,
}

pub type Reply = Result<String, Failure>;

/// Exit 1: the call is understood and refused.
pub fn refused(line: impl std::fmt::Display) -> Failure {
    Failure {
        code: 1,
        line: line.to_string(),
    }
}

/// Exit 2: a wrong call, or something broken.
pub fn usage(line: impl std::fmt::Display) -> Failure {
    Failure {
        code: 2,
        line: line.to_string(),
    }
}

impl From<NotAKey> for Failure {
    fn from(bad: NotAKey) -> Failure {
        refused(bad.to_string())
    }
}

/// Print the answer or the one line, and give the exit code.
pub fn finish(reply: Reply) -> ExitCode {
    match reply {
        Ok(text) => {
            print!("{text}");
            ExitCode::SUCCESS
        }
        Err(failure) => {
            eprintln!("prw: {}", failure.line);
            ExitCode::from(failure.code)
        }
    }
}

/// A `--json` answer: `fields` with the version first.
pub fn json(fields: Value) -> String {
    json_versioned(VERSION, fields)
}

/// A `--json` answer whose shape has its own version (a change to the shape is a new version).
pub fn json_versioned(version: u32, fields: Value) -> String {
    let mut body = Map::new();
    body.insert("version".into(), version.into());
    if let Value::Object(fields) = fields {
        body.extend(fields);
    }
    format!("{}\n", Value::Object(body))
}

/// A call split at its first `--`: the words and flags before it, and the command after it.
pub fn split_command(raw: &[String]) -> (&[String], &[String]) {
    match raw.iter().position(|token| token == "--") {
        Some(at) => (&raw[..at], &raw[at + 1..]),
        None => (raw, &[]),
    }
}

/// The words and the flags of one call, in any order.
pub struct Args {
    words: Vec<String>,
    flags: Vec<(String, Option<String>)>,
    /// For each flag, how many words came before it: `ask` ties a flag to the question just before it.
    after: Vec<usize>,
}

impl Args {
    pub fn parse(raw: &[String]) -> Result<Args, Failure> {
        let mut words = Vec::new();
        let (mut flags, mut after) = (Vec::new(), Vec::new());
        let mut tokens = raw.iter();
        while let Some(token) = tokens.next() {
            if token == "--" {
                // what follows is paths or a command, never flags
                words.push(token.clone());
                words.extend(tokens.by_ref().cloned());
            } else if VALUED.contains(&token.as_str()) {
                // a flag with no value is kept without one: the word it belongs to says its own usage line
                flags.push((token.clone(), tokens.next().cloned()));
                after.push(words.len());
            } else if PLAIN.contains(&token.as_str()) {
                flags.push((token.clone(), None));
                after.push(words.len());
            } else if token.starts_with("--") {
                return Err(usage(format!("{token} is not a flag of any word")));
            } else {
                words.push(token.clone());
            }
        }
        Ok(Args {
            words,
            flags,
            after,
        })
    }

    pub fn words(&self) -> Vec<&str> {
        self.words.iter().map(String::as_str).collect()
    }

    /// True when the plain flag `name` is there.
    pub fn has(&self, name: &str) -> bool {
        self.flags.iter().any(|(flag, _)| flag == name)
    }

    pub fn json(&self) -> bool {
        self.flags.iter().any(|(name, _)| name == "--json")
    }

    /// Every value of a flag given more than once, in order.
    pub fn all(&self, name: &str) -> Vec<&str> {
        self.flags
            .iter()
            .filter(|(flag, _)| flag == name)
            .filter_map(|(_, value)| value.as_deref())
            .collect()
    }

    /// Every use of the valued flag `name`, in order: (the words before it, its value; none when it has none).
    pub fn placed(&self, name: &str) -> Vec<(usize, Option<&str>)> {
        self.flags
            .iter()
            .zip(&self.after)
            .filter(|((flag, _), _)| flag == name)
            .map(|((_, value), at)| (*at, value.as_deref()))
            .collect()
    }

    pub fn flag(&self, name: &str) -> Option<&str> {
        self.flags
            .iter()
            .find(|(flag, _)| flag == name)
            .and_then(|(_, value)| value.as_deref())
    }
}
