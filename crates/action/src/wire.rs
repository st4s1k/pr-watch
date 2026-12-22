use std::process::ExitCode;

use serde_json::{Map, Value};

use prw_types::binary::Binary;
use prw_types::failure::{usage, Failure, Reply};
use prw_types::statedir::{StateDir, StateDirError};

pub const VERSION: u32 = 1;

pub const NO_WORDS: &str = "none";

pub const VALUED: [&str; 67] = [
    "--add-reviewer",
    "--after",
    "--after-pid",
    "--after-push",
    "--again",
    "--attempt",
    "--base",
    "--body-file",
    "--branch",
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
    "--page",
    "--parent",
    "--pr",
    "--remove-reviewer",
    "--project",
    "--recommended",
    "--reopen",
    "--relaunched",
    "--relates",
    "--reply",
    "--reply-to",
    "--repo",
    "--search",
    "--since",
    "--size",
    "--skip",
    "--source",
    "--started",
    "--state",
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
    "--words",
    "--workflow",
];
const PLAIN: [&str; 40] = [
    "--app",
    "--catalog",
    "--ask",
    "--always",
    "--none",
    "--draft",
    "--drop",
    "--description",
    "--no-code",
    "--auto",
    "--help",
    "--clear",
    "--comments",
    "--dry-run",
    "--facts",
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
    "--inline",
    "--install",
    "--watched-only",
    "--follow",
    "--check",
    "--force",
    "--keep",
    "--leave-app",
    "--old-files",
    "--required",
    "--session-list",
    "--skills",
    "--switch",
    "--ticket-workflow",
    "--watch",
];

pub fn finish(reply: Reply) -> ExitCode {
    match reply {
        Ok(text) => {
            use std::io::Write;
            let mut out = std::io::stdout().lock();
            let _ = out.write_all(text.as_bytes());
            let _ = out.flush();
            ExitCode::SUCCESS
        }
        Err(failure) => {
            eprintln!("{}: {}", Binary::name(), failure.line);
            ExitCode::from(failure.code)
        }
    }
}

pub fn json(fields: Value) -> String {
    json_versioned(VERSION, fields)
}

pub fn json_versioned(version: u32, fields: Value) -> String {
    let mut body = Map::new();
    body.insert("version".into(), version.into());
    if let Value::Object(fields) = fields {
        body.extend(fields);
    }
    format!("{}\n", Value::Object(body))
}

pub fn split_command(raw: &[String]) -> (&[String], &[String]) {
    match raw.iter().position(|token| token == "--") {
        Some(at) => (&raw[..at], &raw[at + 1..]),
        None => (raw, &[]),
    }
}

pub struct Args {
    words: Vec<String>,
    flags: Vec<(String, Option<String>)>,
    after: Vec<usize>,
}

impl Args {
    pub fn parse(raw: &[String]) -> Result<Args, Failure> {
        let mut words = Vec::new();
        let (mut flags, mut after) = (Vec::new(), Vec::new());
        let mut tokens = raw.iter();
        while let Some(token) = tokens.next() {
            if token == "--" {
                words.push(token.clone());
                words.extend(tokens.by_ref().cloned());
            } else if VALUED.contains(&token.as_str()) {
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

    pub fn has(&self, name: &str) -> bool {
        self.flags.iter().any(|(flag, _)| flag == name)
    }

    pub fn json(&self) -> bool {
        self.flags.iter().any(|(name, _)| name == "--json")
    }

    pub fn all(&self, name: &str) -> Vec<&str> {
        self.flags
            .iter()
            .filter(|(flag, _)| flag == name)
            .filter_map(|(_, value)| value.as_deref())
            .collect()
    }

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

    pub fn state_dir(&self) -> Result<StateDir, StateDirError> {
        let given = self.has("--state-dir");
        match self.flag("--state-dir") {
            None | Some("") if given => Err(StateDirError::FlagWithoutFolder),
            folder => StateDir::find(folder),
        }
    }
}

#[cfg(test)]
#[path = "tests/wire.rs"]
mod tests;
