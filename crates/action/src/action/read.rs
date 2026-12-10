use super::Parsed;
use crate::wire::Args;
use prw_types::binary::Binary;
use prw_types::failure::usage;

#[derive(Debug, PartialEq, Eq)]
pub enum Read<'a> {
    List,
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
    PrGrep {
        repo: &'a str,
        n: &'a str,
        pattern: &'a str,
    },
    Prs(Option<&'a str>),
    Ticket(&'a str),
    Board(&'a [&'a str]),
    Log {
        repo: &'a str,
        path: Option<&'a str>,
    },
    Code {
        repo: &'a str,
        pattern: &'a str,
        path: Option<&'a str>,
    },
    CodeShow {
        repo: &'a str,
        path: &'a str,
    },
    PrSave {
        repo: &'a str,
        n: &'a str,
        path: &'a str,
        file: &'a str,
    },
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
        ["save", repo, n, path, file] => Read::PrSave {
            repo,
            n,
            path,
            file,
        },
        ["job", repo, id, file] => Read::Job { repo, id, file },
        ["code", repo, "show", path] => Read::CodeShow { repo, path },
        ["code", repo, pattern] => Read::Code {
            repo,
            pattern,
            path: None,
        },
        ["code", repo, pattern, path] => Read::Code {
            repo,
            pattern,
            path: Some(path),
        },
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
    Grep(&'a [&'a str]),
    Diff {
        repo: &'a str,
        from: &'a str,
        paths: &'a [&'a str],
    },
    Permalink {
        repo: &'a str,
        path: &'a str,
        lines: Option<&'a str>,
    },
}

pub const REFS_USAGE: &str = "usage: {bin} read refs sync | status | ls <repo> [<dir>] | show <repo> <path> | grep [<option>...] <pattern> [<repo>] [-- <path>...] | diff <repo> <from> [-- <path>...] | permalink <repo> <path> [<line>|<from>-<to>]";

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

pub struct GrepWords<'a> {
    pub options: Vec<&'a str>,
    pub patterns: Vec<&'a str>,
    pub repos: Vec<&'a str>,
    pub paths: Vec<&'a str>,
}

impl<'a> GrepWords<'a> {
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
        _ => return Err(usage(Binary::said(REFS_USAGE))),
    })
}

#[cfg(test)]
#[path = "tests/read.rs"]
mod tests;
