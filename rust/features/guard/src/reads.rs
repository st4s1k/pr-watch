//! The reading and searching programs every kind has. A path they name must be inside the folders it may read.
use std::path::Path;

use crate::limits::Limits;

const READS: [&str; 11] = [
    "ls", "cat", "head", "tail", "wc", "grep", "rg", "find", "diff", "stat", "tree",
];
/// Options that run a command, write a file or read another config.
const DENIED: [&str; 14] = [
    "--pre",
    "--filter",
    "--view",
    "--query",
    "-Q",
    "--save-config",
    "--config",
    "---",
    "-exec",
    "-ok",
    "-delete",
    "-rm",
    "-fprint",
    "-fls",
];

pub fn is_read(program: &str) -> bool {
    READS.contains(&program)
}

pub fn check(program: &str, args: &[String], cwd: &Path, limits: &Limits) -> Result<(), String> {
    if let Some(option) = args
        .iter()
        .find(|arg| DENIED.iter().any(|denied| arg.starts_with(denied)))
    {
        return Err(format!(
            "{option} can run a command or write a file; leave it out"
        ));
    }
    if !limits.may_read(".", cwd) {
        return Err(format!("{program} runs only in your own folders"));
    }
    let outside = args.iter().find(|arg| {
        let far = arg.starts_with(['/', '~']) || arg.split(['/', '\\']).any(|part| part == "..");
        far && !limits.may_read(arg, cwd)
    });
    match outside {
        Some(path) => Err(format!(
            "{path} is outside your folders; read only inside them"
        )),
        None => Ok(()),
    }
}
