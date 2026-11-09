//! The reading and searching programs every kind has. A path they name must be inside the folders it may read.
use std::path::Path;

use crate::limits::Limits;

pub const READS: [&str; 11] = [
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

/// The permission rules of the two checks, `pgrep` and `bash -n`.
pub const CHECKS: [&str; 2] = ["pgrep", "bash -n"];

/// `pgrep` only lists: the flags f, l and a and one pattern.
pub fn pgrep(args: &[String]) -> Result<(), String> {
    let flags_ok = args
        .iter()
        .filter_map(|arg| arg.strip_prefix('-'))
        .all(|flags| !flags.is_empty() && flags.chars().all(|flag| "fla".contains(flag)));
    if flags_ok && args.iter().filter(|arg| !arg.starts_with('-')).count() == 1 {
        Ok(())
    } else {
        Err("pgrep runs only with -f, -l, -a and one pattern".into())
    }
}

/// `bash -n <script>` only parses a script of the session's own folder; it runs nothing.
pub fn syntax(args: &[String], cwd: &Path, limits: &Limits) -> Result<(), String> {
    match args {
        [flag, path]
            if flag == "-n"
                && !path.split(['/', '\\']).any(|part| part == "..")
                && limits.may_write(path, cwd) =>
        {
            Ok(())
        }
        _ => Err("bash runs only as bash -n <script> in your folder".into()),
    }
}

pub fn is_read(program: &str) -> bool {
    READS.contains(&program)
}

/// Why `program` may not read what its arguments name: a path outside the folders it may read, its own saved output
/// (of the `session`) apart.
pub fn check(
    program: &str,
    args: &[String],
    (cwd, session): (&Path, Option<&str>),
    limits: &Limits,
) -> Result<(), String> {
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
        far && !limits.may_read(arg, cwd) && !limits.is_own_tool_output(arg, cwd, session)
    });
    match outside {
        Some(path) => Err(format!(
            "{path} is outside your folders; read only inside them"
        )),
        None => Ok(()),
    }
}
