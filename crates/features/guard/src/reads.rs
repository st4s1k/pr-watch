//! The reading and searching programs every kind has. A path they name must be inside the folders it may read.
use crate::limits::expand;
use crate::tools::ToolCall;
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

/// The permission rules of the four checks, `pgrep`, `ps`, `bash -n` and `sed -n`.
pub const CHECKS: [&str; 4] = ["pgrep", "ps", "bash -n", "sed -n"];

/// `ps` only looks at processes: one `-o`/`-O` field list, one `-p` pid list, the flags a, x and w.
const PS_ONLY: &str = "ps runs only with -o <fields>, -O <fields>, -p <pids>, -a, -x, -w";

/// A field list of `ps -o`: comma parts, each a name with an optional `=` and a header of letters and digits.
fn ps_fields(list: &str) -> bool {
    !list.is_empty()
        && list.split(',').all(|part| {
            let (name, header) = part.split_once('=').unwrap_or((part, ""));
            !name.is_empty()
                && name.chars().all(|c| c.is_ascii_lowercase() || c == '%')
                && header.chars().all(|c| c.is_ascii_alphanumeric())
        })
}

/// A pid list of `ps -p`: digits and commas.
fn ps_pids(list: &str) -> bool {
    !list.is_empty()
        && list
            .split(',')
            .all(|pid| !pid.is_empty() && pid.bytes().all(|b| b.is_ascii_digit()))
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

/// A read of the folders a session may look at: the program and the words after it.
pub(crate) struct ReadCall<'a> {
    pub(crate) call: &'a ToolCall<'a>,
    pub(crate) name: &'a str,
    pub(crate) args: &'a [String],
}

impl ReadCall<'_> {
    /// `pgrep` only lists: the flags f, l and a and one pattern.
    pub(crate) fn pgrep(&self) -> Result<(), Error> {
        let args = self.args;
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

    /// `ps` only looks: `-o`/`-O` with fields, `-p` with pids, and the flags a, x and w; no environment (`-E`, `e`).
    pub(crate) fn ps(&self) -> Result<(), Error> {
        let mut args = self.args.iter();
        while let Some(arg) = args.next() {
            let ok = match arg.as_str() {
                "-o" | "-O" => args.next().is_some_and(|list| ps_fields(list)),
                "-p" => args.next().is_some_and(|list| ps_pids(list)),
                flags => flags
                    .strip_prefix('-')
                    .is_some_and(|f| !f.is_empty() && f.chars().all(|c| "axw".contains(c))),
            };
            if !ok {
                return Err(PS_ONLY.into());
            }
        }
        Ok(())
    }

    /// `bash -n <script>` only parses a script of the session's own folder; it runs nothing.
    pub(crate) fn syntax(&self) -> Result<(), Error> {
        match self.args {
            [flag, path]
                if flag == "-n"
                    && !path.split(['/', '\\']).any(|part| part == "..")
                    && self.call.limits.may_write(path, &self.call.cwd) =>
            {
                Ok(())
            }
            _ => Err("bash runs only as bash -n <script> in your folder".into()),
        }
    }

    /// The files of `sed -n <print-only script> <files>`, which reads a part of a file; `-i`, `w`, `e`, `r` and the like give none.
    pub(crate) fn sed_files(args: &[String]) -> Option<&[String]> {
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

    /// Why `name` may not read what its arguments name: a path outside the folders it may read, its own saved output
    /// (of the `session`) apart.
    pub(crate) fn check(&self) -> Result<(), Error> {
        let ToolCall {
            limits,
            cwd,
            session,
            ..
        } = self.call;
        let (program, args) = (self.name, self.args);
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
            let far =
                arg.starts_with(['/', '~']) || arg.split(['/', '\\']).any(|part| part == "..");
            let look = limits.spec.builds
                && ["ls", "stat"].contains(&program)
                && LOOK_ONLY.iter().any(|path| expand(path) == expand(arg));
            far && !look
                && !limits.may_read(arg, cwd)
                && !limits.is_own_tool_output(arg, cwd, *session)
        });
        match outside {
            Some(path) => Err(Error::Refused(format!(
                "{path} is outside your folders; read only inside them"
            ))),
            None => Ok(()),
        }
    }
}
