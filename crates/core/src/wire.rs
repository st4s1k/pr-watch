use std::process::ExitCode;

use serde_json::{Map, Value};

use crate::a2ui::Fault;
use crate::accountid::BadAccountId;
use crate::commitsha::BadCommitSha;
use crate::conversationid::BadConversationId;
use crate::gitlogin::BadGitLogin;
use crate::prkey::NotAKey;
use crate::reponame::BadRepoName;
use crate::reporef::BadRepoRef;
use crate::reposlug::BadRepoSlug;
use crate::sessionid::BadSessionId;
use crate::ticketkey::BadTicketKey;

pub const VERSION: u32 = 1;

const VALUED: [&str; 58] = [
    "--add-reviewer",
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
    "--remove-reviewer",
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
const PLAIN: [&str; 35] = [
    "--app",
    "--catalog",
    "--ask",
    "--always",
    "--none",
    "--drop",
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

#[derive(Debug, PartialEq, Eq)]
pub struct Failure {
    pub code: u8,
    pub line: String,
}

pub type Reply = Result<String, Failure>;

pub fn refused(line: impl std::fmt::Display) -> Failure {
    Failure {
        code: 1,
        line: line.to_string(),
    }
}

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

impl From<BadTicketKey> for Failure {
    fn from(bad: BadTicketKey) -> Failure {
        refused(bad.to_string())
    }
}

impl From<BadRepoName> for Failure {
    fn from(bad: BadRepoName) -> Failure {
        refused(bad.to_string())
    }
}

impl From<BadRepoRef> for Failure {
    fn from(bad: BadRepoRef) -> Failure {
        refused(bad.to_string())
    }
}

impl From<BadRepoSlug> for Failure {
    fn from(bad: BadRepoSlug) -> Failure {
        refused(bad.to_string())
    }
}

impl From<BadCommitSha> for Failure {
    fn from(bad: BadCommitSha) -> Failure {
        refused(bad.to_string())
    }
}

impl From<BadConversationId> for Failure {
    fn from(bad: BadConversationId) -> Failure {
        refused(bad.to_string())
    }
}

impl From<BadSessionId> for Failure {
    fn from(bad: BadSessionId) -> Failure {
        refused(bad.to_string())
    }
}

impl From<BadAccountId> for Failure {
    fn from(bad: BadAccountId) -> Failure {
        refused(bad.to_string())
    }
}

impl From<BadGitLogin> for Failure {
    fn from(bad: BadGitLogin) -> Failure {
        refused(bad.to_string())
    }
}

impl From<Fault> for Failure {
    fn from(fault: Fault) -> Failure {
        refused(fault.line())
    }
}

impl From<rusqlite::Error> for Failure {
    fn from(why: rusqlite::Error) -> Failure {
        usage(format!("pr-watch.db: {why}"))
    }
}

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
}
