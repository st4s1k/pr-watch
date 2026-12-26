use super::*;
use prw_types::binary::Binary;

#[test]
fn a_read_parses_into_what_it_reads_with_its_repo_and_pr_as_said() {
    let none = flags(&[]);
    assert_eq!(parse(&["list"], &none), Some(Read::List));
    assert_eq!(
        parse(&["/api/cards"], &none),
        Some(Read::Address("/api/cards")),
        "an address starts with a slash"
    );
    assert_eq!(parse(&["repo"], &none), Some(Read::Repo(None)));
    assert_eq!(
        parse(&["repo", "orders"], &none),
        Some(Read::Repo(Some("orders")))
    );
    assert_eq!(
        parse(&["pr", "orders", "007"], &none),
        Some(Read::Pr {
            repo: "orders",
            n: "007"
        })
    );
    assert_eq!(
        parse(&["pr", "orders", "7", "diff"], &none),
        Some(Read::PrDiff {
            repo: "orders",
            n: "7",
            from: None
        })
    );
    assert_eq!(
        parse(&["pr", "orders", "7", "diff", "120"], &none),
        Some(Read::PrDiff {
            repo: "orders",
            n: "7",
            from: Some("120")
        })
    );
    assert_eq!(
        parse(&["pr", "orders", "7", "range", "abc", "def"], &none),
        Some(Read::PrRange {
            repo: "orders",
            n: "7",
            old: "abc",
            new: "def"
        })
    );
    assert_eq!(
        parse(&["pr", "orders", "7", "file", "src/a.rs"], &none),
        Some(Read::PrFile {
            repo: "orders",
            n: "7",
            path: "src/a.rs"
        })
    );
    assert_eq!(
        parse(&["save", "orders", "7", "a/b.png", "/pad/b.png"], &none),
        Some(Read::PrSave {
            repo: "orders",
            n: "7",
            path: "a/b.png",
            file: "/pad/b.png"
        })
    );
    assert_eq!(
        parse(
            &["checks", "orders", "7"],
            &flags(&["--required", "--watch"])
        ),
        Some(Read::Checks {
            repo: "orders",
            n: "7",
            required: true,
            watch: true
        })
    );
    assert_eq!(
        parse(
            &["runs", "orders"],
            &flags(&["--branch", "main", "--workflow", "ci.yml", "--head", "abc"])
        ),
        Some(Read::Runs {
            repo: "orders",
            branch: Some("main".into()),
            workflow: Some("ci.yml".into()),
            head: Some("abc".into())
        })
    );
    assert_eq!(
        parse(&["runs", "orders", "99"], &flags(&["--attempt", "2"])),
        Some(Read::RunJobs {
            repo: "orders",
            run: "99",
            attempt: Some(2)
        })
    );
    assert_eq!(
        parse(&["run-log", "orders", "99", "/pad/run.log"], &none),
        Some(Read::RunLog {
            repo: "orders",
            run: "99",
            file: "/pad/run.log"
        })
    );
    assert_eq!(
        parse(&["prs"], &none),
        Some(Read::Prs {
            which: None,
            state: None,
            search: None
        })
    );
    assert_eq!(
        parse(
            &["prs", "orders"],
            &flags(&["--state", "merged", "--search", "PRJ-1"])
        ),
        Some(Read::Prs {
            which: Some("orders"),
            state: Some("merged".into()),
            search: Some("PRJ-1".into())
        })
    );
    assert_eq!(
        parse(&["comments", "orders", "7"], &none),
        Some(Read::Comments {
            repo: "orders",
            n: Some("7"),
            page: None
        })
    );
    assert_eq!(
        parse(&["comments", "orders"], &flags(&["--page", "2"])),
        Some(Read::Comments {
            repo: "orders",
            n: None,
            page: Some(2)
        })
    );
    assert_eq!(
        parse(&["ticket", "SHOP-12"], &none),
        Some(Read::Ticket("SHOP-12"))
    );
    assert_eq!(parse(&["board"], &none), Some(Read::Board(&[])));
    assert_eq!(
        parse(&["board", "late", "orders"], &none),
        Some(Read::Board(&["late", "orders"]))
    );
    assert_eq!(
        parse(&["log", "orders"], &none),
        Some(Read::Log {
            repo: "orders",
            path: None
        })
    );
    assert_eq!(
        parse(&["log", "orders", "src"], &none),
        Some(Read::Log {
            repo: "orders",
            path: Some("src")
        })
    );
    assert_eq!(
        parse(&["code", "orders", "unwrap"], &none),
        Some(Read::Code {
            repo: "orders",
            pattern: "unwrap",
            path: None
        })
    );
    assert_eq!(
        parse(&["code", "orders", "unwrap", "src"], &none),
        Some(Read::Code {
            repo: "orders",
            pattern: "unwrap",
            path: Some("src")
        })
    );
    assert_eq!(
        parse(&["code", "orders", "show", "src/a.rs"], &none),
        Some(Read::CodeShow {
            repo: "orders",
            path: "src/a.rs"
        })
    );
}

#[test]
fn a_read_in_a_shape_no_read_takes_parses_into_none() {
    let none = flags(&[]);
    for rest in [
        &[][..],
        &["cards"],
        &["list", "more"],
        &["repo", "a", "b"],
        &["pr", "orders"],
        &["pr", "orders", "7", "lines", "3"],
        &["prs", "orders", "more"],
        &["checks", "orders"],
        &["runs"],
        &["run-log", "orders", "9"],
        &["comments"],
        &["ticket"],
        &["log"],
        &["code", "orders"],
        &["code", "orders", "show", "a", "b"],
    ] {
        assert_eq!(parse(rest, &none), None, "{rest:?}");
    }
    assert_eq!(
        parse(&["runs", "orders", "99"], &flags(&["--attempt", "x"])),
        None
    );
    assert_eq!(
        parse(&["comments", "orders"], &flags(&["--page", "x"])),
        None
    );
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
        assert_eq!(refs(rest), Err(usage(Binary::said(REFS_USAGE))), "{rest:?}");
    }
}

fn flags(raw: &[&str]) -> Args {
    let raw: Vec<String> = raw.iter().map(std::string::ToString::to_string).collect();
    Args::parse(&raw).expect("the flags")
}

#[test]
fn read_session_takes_an_id_and_an_optional_last() {
    assert_eq!(
        session(&["s-1"], &flags(&[])),
        Some(Read::Session {
            id: "s-1",
            last: None
        })
    );
    assert_eq!(
        session(&["s-1"], &flags(&["--last", "5"])),
        Some(Read::Session {
            id: "s-1",
            last: Some(5)
        })
    );
    assert_eq!(session(&["s-1"], &flags(&["--last", "x"])), None);
    assert_eq!(session(&[], &flags(&[])), None);
    assert_eq!(session(&["s-1", "s-2"], &flags(&[])), None);
}

#[test]
fn read_card_takes_a_ticket_key_or_a_pr_key() {
    let none = flags(&[]);
    assert_eq!(
        parse(&["card", "API-8120"], &none),
        Some(Read::Card("API-8120"))
    );
    assert_eq!(
        parse(&["card", "orders#186"], &none),
        Some(Read::Card("orders#186"))
    );
    assert_eq!(parse(&["card"], &none), None);
    assert_eq!(parse(&["card", "API-8120", "more"], &none), None);
}

#[test]
fn grep_words_allows_safe_flags_and_refuses_disallowed_options() {
    let ok = GrepWords::of(&["-i", "-l", "-c", "-C", "2", "hit", "arch", "--", "docs"]).unwrap();
    assert_eq!(ok.options, ["-i", "-l", "-c", "-C", "2"]);
    assert_eq!(ok.patterns, ["-e", "hit"]);
    assert_eq!(ok.repos, ["arch"]);
    assert_eq!(ok.paths, ["docs"]);

    let bundled = GrepWords::of(&["-il", "--context=3", "-e", "-dash", "arch"]).unwrap();
    assert_eq!(bundled.options, ["-il", "--context=3"]);
    assert_eq!(bundled.patterns, ["-e", "-dash"]);

    for bad in [
        &["--open-files-in-pager=sh", "hit"][..],
        &["--open-files-in-pager", "sh", "hit"],
        &["--ext-diff", "hit"],
        &["--textconv", "hit"],
        &["-O", "sh", "hit"],
        &["-Osh", "hit"],
        &["-f", "/etc/passwd", "hit"],
        &["--file=/etc/passwd", "hit"],
        &["--no-index", "hit"],
        &["--recurse-submodules", "hit"],
        &["-C", "abc", "hit"],
        &["-C"],
        &["-e"],
    ] {
        assert!(GrepWords::of(bad).is_err(), "{bad:?}");
    }
}
