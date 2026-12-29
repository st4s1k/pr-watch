use std::io::Write;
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
const PLAIN: [&str; 36] = [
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
    "--remove",
    "--mark",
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
    "--required",
    "--session-list",
    "--skills",
    "--ticket-workflow",
    "--watch",
];

pub fn finish(reply: Reply) -> ExitCode {
    Args::finish_to(
        reply,
        &mut std::io::stdout().lock(),
        &mut std::io::stderr().lock(),
    )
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
    match raw.iter().position(|arg| arg == "--") {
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
    pub fn finish_to(
        reply: Reply,
        out: &mut impl std::io::Write,
        err: &mut impl std::io::Write,
    ) -> ExitCode {
        match reply {
            Ok(text) => {
                let clean = prw_types::redact::Redact::redact_output(&text);
                if let Err(why) = out.write_all(clean.as_bytes()).and_then(|()| out.flush()) {
                    if why.kind() != std::io::ErrorKind::BrokenPipe {
                        let _ = writeln!(err, "{}: {why}", Binary::name());
                        let _ = err.flush();
                    }
                    return ExitCode::from(1);
                }
                ExitCode::SUCCESS
            }
            Err(failure) => {
                let clean = prw_types::redact::Redact::redact(&failure.line);
                let _ = writeln!(err, "{}: {clean}", Binary::name());
                let _ = err.flush();
                ExitCode::from(failure.code)
            }
        }
    }

    pub fn write_ipc(bytes: &[u8]) {
        if bytes.is_empty() {
            return;
        }
        #[cfg(unix)]
        let cloned = {
            use std::os::fd::AsFd;
            std::io::stdout().as_fd().try_clone_to_owned().ok()
        };
        #[cfg(windows)]
        let cloned = {
            use std::os::windows::io::AsHandle;
            std::io::stdout().as_handle().try_clone_to_owned().ok()
        };
        if let Some(handle) = cloned {
            let mut out = std::fs::File::from(handle);
            let _ = out.write_all(bytes);
            let _ = out.flush();
        }
    }

    pub fn parse(raw: &[String]) -> Result<Args, Failure> {
        let mut words = Vec::new();
        let (mut flags, mut after) = (Vec::new(), Vec::new());
        let mut args = raw.iter();
        while let Some(arg) = args.next() {
            if arg == "--" {
                words.push(arg.clone());
                words.extend(args.by_ref().cloned());
            } else if VALUED.contains(&arg.as_str()) {
                let value = match args.next() {
                    Some(value) => Some(value.clone()),
                    None if arg == "--note"
                        && words.first().map(String::as_str) == Some("question") =>
                    {
                        None
                    }
                    None if arg == "--state-dir" => {
                        return Err(usage("--state-dir needs a folder"));
                    }
                    None => return Err(usage(format!("{arg} needs a value"))),
                };
                flags.push((arg.clone(), value));
                after.push(words.len());
            } else if PLAIN.contains(&arg.as_str()) {
                flags.push((arg.clone(), None));
                after.push(words.len());
            } else if arg.starts_with("--") {
                return Err(usage(format!("{arg} is not a flag of any word")));
            } else {
                words.push(arg.clone());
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
        match self.flag("--state-dir") {
            Some("") => Err(StateDirError::FlagWithoutFolder),
            folder => StateDir::find(folder),
        }
    }
}

#[cfg(test)]
#[path = "tests/wire.rs"]
mod tests;
