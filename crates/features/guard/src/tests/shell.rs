use super::{CommandLine, Redirect, System};
use crate::Error;

#[test]
fn plain_command_splits_literal_words_and_tracks_globs() {
    let line = CommandLine::parse("grep -rn 'a b' src/*.rs").unwrap();
    assert_eq!(line.parts.len(), 1);
    let words: Vec<&str> = line.parts[0]
        .words
        .iter()
        .map(|w| w.text.as_str())
        .collect();
    assert_eq!(words, &["grep", "-rn", "a b", "src/*.rs"]);
    assert_eq!(line.parts[0].words[3].glob_prefix.as_deref(), Some("src/"));

    let quoted_glob = CommandLine::parse(r#"git grep -l "x" -- "*.java""#).unwrap();
    let qwords: Vec<&str> = quoted_glob.parts[0]
        .words
        .iter()
        .map(|w| w.text.as_str())
        .collect();
    assert_eq!(qwords, &["git", "grep", "-l", "x", "--", "*.java"]);
    assert!(quoted_glob.parts[0].words[5].glob_prefix.is_none());
}

#[test]
fn pipelines_lists_redirects_and_quoted_heredocs_parse_into_parts() {
    let pipe = CommandLine::parse("grep -rn x a.txt | sort | head -5").unwrap();
    assert_eq!(pipe.parts.len(), 3);

    let list = CommandLine::parse("cat a.txt && git status || echo fail; ls\npwd").unwrap();
    assert_eq!(list.parts.len(), 5);

    let redir = CommandLine::parse("cat < in.txt > out.txt 2>&1").unwrap();
    assert_eq!(
        redir.parts[0].redirects,
        vec![
            Redirect::Read("in.txt".into()),
            Redirect::Write("out.txt".into()),
            Redirect::DupStderrToStdout,
        ]
    );

    let heredoc = CommandLine::parse("cat <<'EOF'\nhello $USER\nEOF").unwrap();
    assert_eq!(heredoc.parts[0].redirects, vec![Redirect::HeredocQuoted]);
}

#[test]
fn parse_error_and_open_quotes_are_refused() {
    for bad in ["git log (", "&&", "ls | | cat", "ls `id", "cat )"] {
        let err = CommandLine::parse(bad).unwrap_err();
        assert!(matches!(err, Error::Shell(_)), "{bad}: {err}");
    }

    for open in [r#"git log "unclosed"#, "git log 'unclosed", r#"echo "a\""#] {
        let err = CommandLine::parse(open).unwrap_err();
        assert!(
            matches!(err, Error::Shell(ref msg) if msg.contains("a quote is not closed")),
            "{open}: {err}"
        );
    }
}

#[test]
fn unsupported_shell_constructs_are_refused_with_hints() {
    for form in [
        "(ls)",
        "$(pwd)",
        "`pwd`",
        "A=1 ls",
        "while true; do ls; done",
        "if true; then ls; fi",
        "for f in a b; do cat a; done",
        "case x in x) ls;; esac",
        "f() { ls; }",
        "ls {a,b}",
        "cat <(ls)",
        "cat <<EOF\nhi\nEOF",
        "# comment",
        "echo $HOME",
        "=git",
        "ls &",
    ] {
        let err = CommandLine::parse(form).unwrap_err();
        assert!(matches!(err, Error::Shell(_)), "{form}: {err}");
    }

    for expands in [
        r#"grep "$N" f"#,
        r#"grep "${N}" f"#,
        r#"grep "$(pwd)" f"#,
        r#"grep "`id`" f"#,
    ] {
        let err = CommandLine::parse(expands).unwrap_err();
        assert!(matches!(err, Error::Expands), "{expands}: {err}");
    }
}

#[test]
fn trailing_dollar_in_double_quotes_passes_as_literal() {
    let line = CommandLine::parse(r#"grep -nE "Skipped: [0-9]+$" build.log"#).unwrap();
    let words: Vec<&str> = line.parts[0]
        .words
        .iter()
        .map(|w| w.text.as_str())
        .collect();
    assert_eq!(words, &["grep", "-nE", "Skipped: [0-9]+$", "build.log"]);
}

#[test]
fn backslash_windows_refuses_parses_on_mac_and_linux() {
    for win_bad in [
        r"grep foo\ bar src/a.rs",
        r"cat dir\file.txt",
        r#"grep "a\$b" src/a.rs"#,
        r#"grep "a\`b" src/a.rs"#,
        r#"grep "a\"b" src/a.rs"#,
        r#"grep "a\\b" src/a.rs"#,
    ] {
        assert!(
            CommandLine::parse_for(win_bad, System::Mac).is_ok(),
            "mac: {win_bad}"
        );
        assert!(
            CommandLine::parse_for(win_bad, System::Linux).is_ok(),
            "linux: {win_bad}"
        );
        let err = CommandLine::parse_for(win_bad, System::Windows).unwrap_err();
        assert!(
            matches!(err, Error::Shell(ref msg) if msg.contains("use / or single quotes")),
            "{win_bad}: {err}"
        );
    }
}

#[test]
fn windows_backslash_rule_allows_safe_regex_and_single_quotes() {
    let unix_space = CommandLine::parse_for(r"grep foo\ bar src/a.rs", System::Linux).unwrap();
    let words: Vec<&str> = unix_space.parts[0]
        .words
        .iter()
        .map(|w| w.text.as_str())
        .collect();
    assert_eq!(words, &["grep", "foo bar", "src/a.rs"]);

    for win_bad in [
        r"grep foo\ bar src/a.rs",
        r"cat dir\file.txt",
        r#"grep "a\$b" src/a.rs"#,
        r#"grep "a\`b" src/a.rs"#,
        r#"grep "a\"b" src/a.rs"#,
        r#"grep "a\\b" src/a.rs"#,
    ] {
        let err = CommandLine::parse_for(win_bad, System::Windows).unwrap_err();
        assert!(
            matches!(err, Error::Shell(ref msg) if msg.contains("use / or single quotes")),
            "{win_bad}: {err}"
        );
    }

    for both_ok in [
        r#"grep "a\.b" src/a.rs"#,
        r"grep 'a\b' src/a.rs",
        "cat dir/file.txt",
    ] {
        assert!(
            CommandLine::parse_for(both_ok, System::Linux).is_ok(),
            "unix: {both_ok}"
        );
        assert!(
            CommandLine::parse_for(both_ok, System::Windows).is_ok(),
            "win: {both_ok}"
        );
    }
}

#[test]
fn only_bare_tilde_and_tilde_slash_pass_tilde_check() {
    for bad in [
        "cat ~root/.ssh/id_rsa",
        "cat ~+/secret",
        "cat ~-/secret",
        "git diff --output=~root/x",
        "javap -cp target:~root/a.jar com.example.Foo",
        r#"cat ~""/x"#,
    ] {
        let err = CommandLine::parse(bad).unwrap_err();
        assert!(matches!(err, Error::Shell(_)), "{bad}: {err}");
    }

    for ok in [
        "cat ~/.claude/skills/prw-pr-review/SKILL.md",
        "javap -cp target:~/.m2/repository/a/1/a-1.jar com.example.Foo",
        "git show HEAD~1",
        "grep '~root' a.txt",
    ] {
        assert!(CommandLine::parse(ok).is_ok(), "{ok}");
    }
}

#[test]
fn escaped_and_quoted_bracket_traversal_globs_are_refused() {
    for bad in [
        r"cat s*c/.[\].]/.[\].]/.[\].]/secret",
        r"cat s*c/.[\!-.]/.[\!-.]/.[\!-.]/secret",
        r"cat .[\].]/secret",
        r"cat .[a\].]/secret",
        r"cat .[]\].]/secret",
        r"cat .[\!-.]/secret",
        r"cat .[\^.]/secret",
        r"cat .[!a\]x]/secret",
        r"cat .[!!\-0]/secret",
        r"cat .[\.]/secret",
        "cat .[']'.]/secret",
        r#"cat .["]".]/secret"#,
        "cat .['!'-'.']/secret",
        r#"cat .["!"-.]/secret"#,
        "cat '.'*/foo",
        "cat '.'?/foo",
    ] {
        let err = CommandLine::parse_for(bad, System::Mac).unwrap_err();
        assert!(matches!(err, Error::Shell(_)), "{bad}: {err}");
    }
}

#[test]
fn quoted_or_escaped_literal_segments_before_wildcards_are_allowed() {
    let single = CommandLine::parse("cat '.*'/foo*").unwrap();
    assert_eq!(single.parts[0].words[1].text, ".*/foo*");
    assert_eq!(
        single.parts[0].words[1].glob_prefix.as_deref(),
        Some(".*/foo")
    );
    assert!(!single.parts[0].words[1].has_parent_or_glob_traversal());

    for ok in [
        r#"cat ".*"/foo*"#,
        "cat '.?'/foo*",
        "cat '.[.]'/foo*",
        "cat a/'.*'/foo*",
    ] {
        assert!(CommandLine::parse(ok).is_ok(), "{ok}");
    }

    for unix_ok in [
        r"cat \.\*/foo*",
        r"cat .[\]]/foo*",
        r"cat .[\!a]/foo*",
        r"cat .[!a\].]/foo*",
    ] {
        assert!(
            CommandLine::parse_for(unix_ok, System::Mac).is_ok(),
            "{unix_ok}"
        );
    }

    let parent = CommandLine::parse("cat '..'/foo*").unwrap();
    assert!(parent.parts[0].words[1].has_parent_or_glob_traversal());
}

#[test]
fn cross_slash_bracket_and_posix_equivalence_or_collating_traversals_are_refused() {
    for bad in [
        "cat .[[=.=]]/outside/*",
        "cat .[[...]]/outside/*",
        "cat .[[=.=]]/.[[=.=]]/.[[=.=]]/.pr-watch/tokens/*",
        "cat .[[.!.]-[.0.]]/outside/*",
    ] {
        let err = CommandLine::parse_for(bad, System::Mac).unwrap_err();
        assert!(matches!(err, Error::Shell(_)), "{bad}: {err}");
    }

    for parent_glob in [
        "cat [a/../../outside.tx[t]",
        "cat [a/../../../.pr-watch/tokens/[a-z]*",
    ] {
        let parsed = CommandLine::parse_for(parent_glob, System::Mac).unwrap();
        assert!(
            parsed.parts[0].words[1].has_parent_or_glob_traversal(),
            "{parent_glob}"
        );
    }

    for ok in ["cat .[[=a=]]/foo*", "cat .[[.a.]]/foo*"] {
        assert!(CommandLine::parse_for(ok, System::Mac).is_ok(), "{ok}");
    }
}

#[test]
fn backslash_in_bracket_and_single_bracket_posix_traversals_are_refused() {
    for bad in [
        r"cat */.[!\\]/.[!\\]/outside/*",
        r"cat */.[!'\']/.[!'\']/outside/*",
        r"rm -rf target/*/.[!\\]/.[!\\]/.[!\\]/outside/*",
        "cat .[.[.a.]/outside/*",
        "cat .[.[=a=]/outside/*",
        "cat .[.[:alpha:]/outside/*",
        "cat .[[..]/outside/*",
        "cat [a[.][.]/outside/*",
    ] {
        let err = CommandLine::parse_for(bad, System::Mac).unwrap_err();
        assert!(matches!(err, Error::Shell(_)), "{bad}: {err}");
    }
}
