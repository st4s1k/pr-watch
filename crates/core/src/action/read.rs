//! The words of `prw read`, typed: what a chat reads (`Read`) and the reference repos, `prw read refs` (`Refs`).
//! Each is parsed once, by `Action::parse`. A `read refs` in a shape it does not take parses into its usage line
//! (`Parsed`). A `read` in a wrong shape parses into none: its line names only the reads of the calling session's
//! kind, so its owner writes it.
use super::Parsed;
use crate::wire::{usage, Args};

/// One read of a chat. A repo and a PR stay as they were said: the settings name the repo.
#[derive(Debug, PartialEq, Eq)]
pub enum Read<'a> {
    List,
    /// An address of the page, such as `/api/cards`.
    Address(&'a str),
    Pr {
        repo: &'a str,
        n: &'a str,
    },
    PrDiff {
        repo: &'a str,
        n: &'a str,
        from: &'a str,
    },
    PrRange {
        repo: &'a str,
        n: &'a str,
        old: &'a str,
        new: &'a str,
    },
    PrFile {
        repo: &'a str,
        n: &'a str,
        path: &'a str,
    },
    /// `pr <repo> <n> grep <pattern>`: a search in the code at the PR's head.
    PrGrep {
        repo: &'a str,
        n: &'a str,
        pattern: &'a str,
    },
    /// `prs [all|<repo>]`.
    Prs(Option<&'a str>),
    Ticket(&'a str),
    /// `board [open|<words>]`.
    Board(&'a [&'a str]),
    Log {
        repo: &'a str,
        path: Option<&'a str>,
    },
    Code {
        repo: &'a str,
        pattern: &'a str,
    },
    CodeShow {
        repo: &'a str,
        path: &'a str,
    },
    /// `job <repo> <job-id> <file>`: a CI job's log saved to a file.
    Job {
        repo: &'a str,
        id: &'a str,
        file: &'a str,
    },
    Session {
        id: &'a str,
        last: Option<usize>,
    },
    Card(&'a str),
}

/// The words after `read`: none for a shape no read takes.
pub(super) fn parse<'a>(rest: &'a [&'a str]) -> Option<Read<'a>> {
    Some(match rest {
        ["list"] => Read::List,
        [address] if address.starts_with('/') => Read::Address(address),
        ["pr", repo, n] => Read::Pr { repo, n },
        ["pr", repo, n, "diff", from] => Read::PrDiff { repo, n, from },
        ["pr", repo, n, "range", old, new] => Read::PrRange { repo, n, old, new },
        ["pr", repo, n, "file", path] => Read::PrFile { repo, n, path },
        ["pr", repo, n, "grep", pattern] => Read::PrGrep { repo, n, pattern },
        ["prs"] => Read::Prs(None),
        ["prs", which] => Read::Prs(Some(which)),
        ["ticket", key] => Read::Ticket(key),
        ["card", target] => Read::Card(target),
        ["board", words @ ..] => Read::Board(words),
        ["log", repo] => Read::Log { repo, path: None },
        ["log", repo, path] => Read::Log {
            repo,
            path: Some(path),
        },
        ["job", repo, id, file] => Read::Job { repo, id, file },
        ["code", repo, "show", path] => Read::CodeShow { repo, path },
        ["code", repo, pattern] => Read::Code { repo, pattern },
        _ => return None,
    })
}

pub(super) fn session<'a>(rest: &'a [&'a str], args: &Args) -> Option<Read<'a>> {
    let [id] = rest else {
        return None;
    };
    let last = args.flag("--last").map(str::parse).transpose().ok()?;
    Some(Read::Session { id, last })
}

/// One read of the reference repos.
#[derive(Debug, PartialEq, Eq)]
pub enum Refs<'a> {
    Sync,
    Status,
    Ls {
        repo: &'a str,
        dir: Option<&'a str>,
    },
    Show {
        repo: &'a str,
        path: &'a str,
    },
    /// `grep [<option>...] <pattern> [<repo>] [-- <path>...]`: the options are git's, so its owner reads them.
    Grep(&'a [&'a str]),
    /// `diff <repo> <from> [-- <path>...]`.
    Diff {
        repo: &'a str,
        from: &'a str,
        paths: &'a [&'a str],
    },
    /// `permalink <repo> <path> [<line>|<from>-<to>]`.
    Permalink {
        repo: &'a str,
        path: &'a str,
        lines: Option<&'a str>,
    },
}

/// The refs forms in full, for the usage a session of another kind gets for `prw read`.
pub const REFS_USAGE: &str = "usage: prw read refs sync | status | ls <repo> [<dir>] | show <repo> <path> | grep [<option>...] <pattern> [<repo>] [-- <path>...] | diff <repo> <from> [-- <path>...] | permalink <repo> <path> [<line>|<from>-<to>]";

/// grep options whose value may be the next word (`-A 3`); `-e` takes the pattern the same way.
const GREP_VALUED: [&str; 8] = [
    "-A",
    "-B",
    "-C",
    "-m",
    "--after-context",
    "--before-context",
    "--context",
    "--max-count",
];

/// The words of `refs grep [<option>...] <pattern> [<repo>] [-- <path>...]`, split by the one parser both the read
/// and the guard use.
pub struct GrepWords<'a> {
    /// The options, each with its value.
    pub options: Vec<&'a str>,
    /// `-e <pattern>` pairs, or the one bare pattern as `-e <pattern>`; empty when there is none.
    pub patterns: Vec<&'a str>,
    /// What is left after the options and the pattern: the repos.
    pub repos: Vec<&'a str>,
    /// The words after `--`.
    pub paths: Vec<&'a str>,
}

impl<'a> GrepWords<'a> {
    /// Splits the words after `grep`.
    pub fn of(said: &[&'a str]) -> Self {
        let (mut args, paths) = match said.iter().position(|a| *a == "--") {
            Some(at) => (said[..at].to_vec(), said[at + 1..].to_vec()),
            None => (said.to_vec(), Vec::new()),
        };
        let (mut options, mut patterns) = (Vec::new(), Vec::new());
        while args.first().is_some_and(|a| a.starts_with('-')) {
            let option = args.remove(0);
            if (option == "-e" || GREP_VALUED.contains(&option)) && !args.is_empty() {
                let target = if option == "-e" {
                    &mut patterns
                } else {
                    &mut options
                };
                target.extend([option, args.remove(0)]);
            } else {
                options.push(option);
            }
        }
        if patterns.is_empty() && !args.is_empty() {
            patterns = vec!["-e", args.remove(0)];
        }
        Self {
            options,
            patterns,
            repos: args,
            paths,
        }
    }
}

/// The words after `read refs`.
pub(super) fn refs<'a>(rest: &'a [&'a str]) -> Parsed<Refs<'a>> {
    Ok(match rest {
        ["sync"] => Refs::Sync,
        ["status"] => Refs::Status,
        ["ls", repo] => Refs::Ls { repo, dir: None },
        ["ls", repo, dir] => Refs::Ls {
            repo,
            dir: Some(dir),
        },
        ["show", repo, path] => Refs::Show { repo, path },
        ["grep", said @ ..] => Refs::Grep(said),
        ["diff", repo, from] => Refs::Diff {
            repo,
            from,
            paths: &[],
        },
        ["diff", repo, from, "--", paths @ ..] => Refs::Diff { repo, from, paths },
        ["permalink", repo, path] => Refs::Permalink {
            repo,
            path,
            lines: None,
        },
        ["permalink", repo, path, lines] => Refs::Permalink {
            repo,
            path,
            lines: Some(lines),
        },
        _ => return Err(usage(REFS_USAGE)),
    })
}

#[cfg(test)]
#[path = "tests/read.rs"]
mod tests;
