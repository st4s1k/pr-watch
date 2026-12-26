use super::Parsed;
use crate::wire::Args;
use prw_types::binary::Binary;
use prw_types::failure::usage;

#[derive(Debug, PartialEq, Eq)]
pub enum Read<'a> {
    List,
    Address(&'a str),
    Repo(Option<&'a str>),
    Pr {
        repo: &'a str,
        n: &'a str,
    },
    PrDiff {
        repo: &'a str,
        n: &'a str,
        from: Option<&'a str>,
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
    Checks {
        repo: &'a str,
        n: &'a str,
        required: bool,
        watch: bool,
    },
    Runs {
        repo: &'a str,
        branch: Option<String>,
        workflow: Option<String>,
        head: Option<String>,
    },
    RunJobs {
        repo: &'a str,
        run: &'a str,
        attempt: Option<u32>,
    },
    RunLog {
        repo: &'a str,
        run: &'a str,
        file: &'a str,
    },
    Prs {
        which: Option<&'a str>,
        state: Option<String>,
        search: Option<String>,
    },
    Comments {
        repo: &'a str,
        n: Option<&'a str>,
        page: Option<u32>,
    },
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

pub(super) fn parse<'a>(rest: &'a [&'a str], args: &Args) -> Option<Read<'a>> {
    Some(match rest {
        ["list"] => Read::List,
        [address] if address.starts_with('/') => Read::Address(address),
        ["repo"] => Read::Repo(None),
        ["repo", name] => Read::Repo(Some(name)),
        ["pr", repo, n] => Read::Pr { repo, n },
        ["pr", repo, n, "diff"] => Read::PrDiff {
            repo,
            n,
            from: None,
        },
        ["pr", repo, n, "diff", from] => Read::PrDiff {
            repo,
            n,
            from: Some(from),
        },
        ["pr", repo, n, "range", old, new] => Read::PrRange { repo, n, old, new },
        ["pr", repo, n, "file", path] => Read::PrFile { repo, n, path },
        ["pr", repo, n, "grep", pattern] => Read::PrGrep { repo, n, pattern },
        ["checks", repo, n] => Read::Checks {
            repo,
            n,
            required: args.has("--required"),
            watch: args.has("--watch"),
        },
        ["runs", repo] => Read::Runs {
            repo,
            branch: args.flag("--branch").map(String::from),
            workflow: args.flag("--workflow").map(String::from),
            head: args.flag("--head").map(String::from),
        },
        ["runs", repo, run] => Read::RunJobs {
            repo,
            run,
            attempt: args.flag("--attempt").map(str::parse).transpose().ok()?,
        },
        ["run-log", repo, run, file] => Read::RunLog { repo, run, file },
        ["prs"] => Read::Prs {
            which: None,
            state: args.flag("--state").map(String::from),
            search: args.flag("--search").map(String::from),
        },
        ["prs", which] => Read::Prs {
            which: Some(which),
            state: args.flag("--state").map(String::from),
            search: args.flag("--search").map(String::from),
        },
        ["comments", repo, n] => Read::Comments {
            repo,
            n: Some(n),
            page: None,
        },
        ["comments", repo] => Read::Comments {
            repo,
            n: None,
            page: args.flag("--page").map(str::parse).transpose().ok()?,
        },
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

const GREP_LONG_VALUED: [&str; 4] = [
    "--after-context",
    "--before-context",
    "--context",
    "--max-count",
];

const GREP_LONG_FLAGS: [&str; 18] = [
    "--ignore-case",
    "--invert-match",
    "--word-regexp",
    "--fixed-strings",
    "--extended-regexp",
    "--basic-regexp",
    "--perl-regexp",
    "--files-with-matches",
    "--name-only",
    "--files-without-match",
    "--count",
    "--line-number",
    "--only-matching",
    "--show-function",
    "--function-context",
    "--full-name",
    "--column",
    "--all-match",
];

const GREP_SHORT_FLAGS: [char; 17] = [
    'i', 'v', 'w', 'F', 'E', 'G', 'P', 'l', 'L', 'c', 'n', 'o', 'I', 'p', 'W', 'h', 'H',
];

#[derive(Debug, PartialEq, Eq)]
pub struct GrepWords<'a> {
    pub options: Vec<&'a str>,
    pub patterns: Vec<&'a str>,
    pub repos: Vec<&'a str>,
    pub paths: Vec<&'a str>,
}

impl<'a> GrepWords<'a> {
    fn is_digits(value: &str) -> bool {
        !value.is_empty() && value.bytes().all(|b| b.is_ascii_digit())
    }

    fn is_safe_flag(option: &str) -> bool {
        if GREP_LONG_FLAGS.contains(&option) {
            return true;
        }
        if let Some(short) = option.strip_prefix('-') {
            return !short.is_empty()
                && !short.starts_with('-')
                && short.chars().all(|c| GREP_SHORT_FLAGS.contains(&c));
        }
        false
    }

    fn is_short_valued(option: &str) -> bool {
        ["-A", "-B", "-C", "-m"]
            .into_iter()
            .any(|prefix| option.strip_prefix(prefix).is_some_and(Self::is_digits))
    }

    fn is_long_valued(option: &str) -> bool {
        option
            .split_once('=')
            .is_some_and(|(flag, value)| GREP_LONG_VALUED.contains(&flag) && Self::is_digits(value))
    }

    pub fn of(said: &[&'a str]) -> Parsed<Self> {
        let (mut args, paths) = match said.iter().position(|a| *a == "--") {
            Some(at) => (said[..at].to_vec(), said[at + 1..].to_vec()),
            None => (said.to_vec(), Vec::new()),
        };
        let (mut options, mut patterns) = (Vec::new(), Vec::new());
        while args.first().is_some_and(|a| a.starts_with('-')) {
            let option = args.remove(0);
            if option == "-e" {
                if args.is_empty() {
                    return Err(usage("missing pattern after -e"));
                }
                patterns.extend([option, args.remove(0)]);
            } else if GREP_VALUED.contains(&option) {
                let Some(value) = args.first().copied().filter(|v| Self::is_digits(v)) else {
                    return Err(usage(format!("invalid value for grep option: {option}")));
                };
                args.remove(0);
                options.extend([option, value]);
            } else if Self::is_safe_flag(option)
                || Self::is_short_valued(option)
                || Self::is_long_valued(option)
            {
                options.push(option);
            } else {
                return Err(usage(format!("disallowed grep option: {option}")));
            }
        }
        if patterns.is_empty() && !args.is_empty() {
            patterns = vec!["-e", args.remove(0)];
        }
        Ok(Self {
            options,
            patterns,
            repos: args,
            paths,
        })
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
