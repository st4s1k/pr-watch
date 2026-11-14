//! The reading and searching programs every kind has. A path they name must be inside the folders it may read.
use std::path::Path;

use crate::limits::Limits;
use crate::Error;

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

/// The permission rules of the three checks, `pgrep`, `bash -n` and `sed -n`.
pub const CHECKS: [&str; 3] = ["pgrep", "bash -n", "sed -n"];

/// `pgrep` only lists: the flags f, l and a and one pattern.
pub fn pgrep(args: &[String]) -> Result<(), Error> {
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
pub fn syntax(args: &[String], cwd: &Path, limits: &Limits) -> Result<(), Error> {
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

/// The rest of `text` after one sed address: a line number, `$` or `/regex/` (no `\\`, so it ends at the first `/`).
fn address(text: &str) -> Option<&str> {
    if let Some(inner) = text.strip_prefix('/') {
        return inner.find('/').map(|end| &inner[end + 1..]);
    }
    let rest = text.trim_start_matches(|c: char| c.is_ascii_digit());
    if rest.len() < text.len() {
        Some(rest)
    } else {
        text.strip_prefix('$')
    }
}

/// A script that only prints lines: `Np`, `N,Mp`, `/re/p`. Never `w`, `e`, `r` or a second command.
fn print_only(script: &str) -> bool {
    if script.contains(['\\', '\n', ';']) {
        return false;
    }
    let Some(rest) = address(script) else {
        return script == "p";
    };
    match rest.strip_prefix(',') {
        Some(second) => address(second) == Some("p"),
        None => rest == "p",
    }
}

/// What a refused `sed` says.
pub const SED_ONLY: &str = "sed runs only as sed -n 'N,Mp' <file> (print lines) in your folders";

/// The files of `sed -n <print-only script> <files>`, which reads a part of a file; `-i`, `w`, `e`, `r` and the like give none.
pub fn sed_files(args: &[String]) -> Option<&[String]> {
    match args {
        [flag, script, files @ ..]
            if flag == "-n"
                && print_only(script)
                && !files.is_empty()
                && !files.iter().any(|file| file.starts_with('-')) =>
        {
            Some(files)
        }
        _ => None,
    }
}

/// What a build session may look at with `ls` or `stat`, never read: the private package repo's settings and the Docker
/// sockets, to tell "no Docker" from a failing test.
const LOOK_ONLY: [&str; 3] = [
    "~/.m2/settings.xml",
    "/var/run/docker.sock",
    "~/.docker/run/docker.sock",
];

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
) -> Result<(), Error> {
    if let Some(option) = args
        .iter()
        .find(|arg| DENIED.iter().any(|denied| arg.starts_with(denied)))
    {
        return Err(Error::Refused(format!(
            "{option} can run a command or write a file; leave it out"
        )));
    }
    if !limits.may_read(".", cwd) {
        return Err(Error::Refused(format!(
            "{program} runs only in your own folders"
        )));
    }
    let outside = args.iter().find(|arg| {
        let far = arg.starts_with(['/', '~']) || arg.split(['/', '\\']).any(|part| part == "..");
        let look = limits.spec.builds
            && ["ls", "stat"].contains(&program)
            && LOOK_ONLY.iter().any(|path| path == arg);
        far && !look && !limits.may_read(arg, cwd) && !limits.is_own_tool_output(arg, cwd, session)
    });
    match outside {
        Some(path) => Err(Error::Refused(format!(
            "{path} is outside your folders; read only inside them"
        ))),
        None => Ok(()),
    }
}
