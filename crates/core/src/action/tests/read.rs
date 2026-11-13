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
