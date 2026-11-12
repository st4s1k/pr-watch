//! The words of `prw read`, typed: what a chat reads (`Read`) and the reference repos, `prw read refs` (`Refs`).
//! Each is parsed once, by `Action::parse`. A `read refs` in a shape it does not take parses into its usage line
//! (`Parsed`). A `read` in a wrong shape parses into none: its line names only the reads of the calling session's
//! kind, so its owner writes it.
use super::Parsed;
use crate::wire::usage;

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
        ["prs"] => Read::Prs(None),
        ["prs", which] => Read::Prs(Some(which)),
        ["ticket", key] => Read::Ticket(key),
        ["board", words @ ..] => Read::Board(words),
        ["log", repo] => Read::Log { repo, path: None },
        ["log", repo, path] => Read::Log {
            repo,
            path: Some(path),
        },
        ["code", repo, "show", path] => Read::CodeShow { repo, path },
        ["code", repo, pattern] => Read::Code { repo, pattern },
        _ => return None,
    })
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

const REFS_USAGE: &str = "usage: prw read refs sync | status | ls <repo> [<dir>] | show <repo> <path> | grep [<option>...] <pattern> [<repo>] [-- <path>...] | diff <repo> <from> [-- <path>...] | permalink <repo> <path> [<line>|<from>-<to>]";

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
mod tests {
    use super::*;

    #[test]
    fn a_read_parses_into_what_it_reads_with_its_repo_and_pr_as_said() {
        assert_eq!(parse(&["list"]), Some(Read::List));
        assert_eq!(
            parse(&["/api/cards"]),
            Some(Read::Address("/api/cards")),
            "an address starts with a slash"
        );
        assert_eq!(
            parse(&["pr", "orders", "007"]),
            Some(Read::Pr {
                repo: "orders",
                n: "007"
            })
        );
        assert_eq!(
            parse(&["pr", "orders", "7", "diff", "120"]),
            Some(Read::PrDiff {
                repo: "orders",
                n: "7",
                from: "120"
            })
        );
        assert_eq!(
            parse(&["pr", "orders", "7", "range", "abc", "def"]),
            Some(Read::PrRange {
                repo: "orders",
                n: "7",
                old: "abc",
                new: "def"
            })
        );
        assert_eq!(
            parse(&["pr", "orders", "7", "file", "src/a.rs"]),
            Some(Read::PrFile {
                repo: "orders",
                n: "7",
                path: "src/a.rs"
            })
        );
        assert_eq!(parse(&["prs"]), Some(Read::Prs(None)));
        assert_eq!(parse(&["prs", "orders"]), Some(Read::Prs(Some("orders"))));
        assert_eq!(parse(&["ticket", "SHOP-12"]), Some(Read::Ticket("SHOP-12")));
        assert_eq!(parse(&["board"]), Some(Read::Board(&[])));
        assert_eq!(
            parse(&["board", "late", "orders"]),
            Some(Read::Board(&["late", "orders"]))
        );
        assert_eq!(
            parse(&["log", "orders"]),
            Some(Read::Log {
                repo: "orders",
                path: None
            })
        );
        assert_eq!(
            parse(&["log", "orders", "src"]),
            Some(Read::Log {
                repo: "orders",
                path: Some("src")
            })
        );
        assert_eq!(
            parse(&["code", "orders", "unwrap"]),
            Some(Read::Code {
                repo: "orders",
                pattern: "unwrap"
            })
        );
        assert_eq!(
            parse(&["code", "orders", "show", "src/a.rs"]),
            Some(Read::CodeShow {
                repo: "orders",
                path: "src/a.rs"
            })
        );
    }

    #[test]
    fn a_read_in_a_shape_no_read_takes_parses_into_none() {
        for rest in [
            &[][..],
            &["cards"],
            &["list", "more"],
            &["pr", "orders"],
            &["pr", "orders", "7", "diff"],
            &["pr", "orders", "7", "lines", "3"],
            &["prs", "orders", "more"],
            &["ticket"],
            &["log"],
            &["code", "orders"],
            &["code", "orders", "show", "a", "b"],
        ] {
            assert_eq!(parse(rest), None, "{rest:?}");
        }
    }

    #[test]
    fn a_read_of_the_reference_repos_parses_into_its_repo_and_its_own_fields() {
        assert_eq!(refs(&["sync"]), Ok(Refs::Sync));
        assert_eq!(refs(&["status"]), Ok(Refs::Status));
        assert_eq!(
            refs(&["ls", "arch"]),
            Ok(Refs::Ls {
                repo: "arch",
                dir: None
            })
        );
        assert_eq!(
            refs(&["ls", "arch", "docs"]),
            Ok(Refs::Ls {
                repo: "arch",
                dir: Some("docs")
            })
        );
        assert_eq!(
            refs(&["show", "arch", "docs/adr.md"]),
            Ok(Refs::Show {
                repo: "arch",
                path: "docs/adr.md"
            })
        );
        assert_eq!(refs(&["grep"]), Ok(Refs::Grep(&[])));
        assert_eq!(
            refs(&["grep", "-i", "queue", "arch", "--", "docs"]),
            Ok(Refs::Grep(&["-i", "queue", "arch", "--", "docs"]))
        );
        assert_eq!(
            refs(&["diff", "arch", "abc1234"]),
            Ok(Refs::Diff {
                repo: "arch",
                from: "abc1234",
                paths: &[]
            })
        );
        assert_eq!(
            refs(&["diff", "arch", "abc1234", "--"]),
            Ok(Refs::Diff {
                repo: "arch",
                from: "abc1234",
                paths: &[]
            })
        );
        assert_eq!(
            refs(&["diff", "arch", "abc1234", "--", "docs", "adr"]),
            Ok(Refs::Diff {
                repo: "arch",
                from: "abc1234",
                paths: &["docs", "adr"]
            })
        );
        assert_eq!(
            refs(&["permalink", "arch", "docs/adr.md"]),
            Ok(Refs::Permalink {
                repo: "arch",
                path: "docs/adr.md",
                lines: None
            })
        );
        assert_eq!(
            refs(&["permalink", "arch", "docs/adr.md", "3-9"]),
            Ok(Refs::Permalink {
                repo: "arch",
                path: "docs/adr.md",
                lines: Some("3-9")
            })
        );
    }

    #[test]
    fn a_read_of_the_reference_repos_in_a_wrong_shape_parses_into_the_usage_line() {
        for rest in [
            &[][..],
            &["sync", "arch"],
            &["ls"],
            &["ls", "arch", "docs", "more"],
            &["show", "arch"],
            &["diff", "arch"],
            &["diff", "arch", "abc1234", "docs"],
            &["permalink", "arch"],
            &["permalink", "arch", "a", "3", "9"],
            &["fetch"],
        ] {
            assert_eq!(refs(rest), Err(usage(REFS_USAGE)), "{rest:?}");
        }
    }
}
