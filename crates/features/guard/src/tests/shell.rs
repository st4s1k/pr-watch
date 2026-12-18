use super::{System, Words, PLAIN};
use crate::Error;

#[test]
fn plain_command_splits_literal_words_and_tracks_globs() {
    let words = Words::split("grep -rn 'a b' src/*.rs").unwrap();
    assert_eq!(&*words, &["grep", "-rn", "a b", "src/*.rs"]);
    assert_eq!(words.expandable(), &["src/*.rs"]);

    let quoted_glob = Words::split(r#"git grep -l "x" -- "*.java""#).unwrap();
    assert_eq!(&*quoted_glob, &["git", "grep", "-l", "x", "--", "*.java"]);
    assert_eq!(quoted_glob.expandable(), &[] as &[&str]);
}

#[test]
fn parse_error_and_open_quotes_are_refused() {
    for bad in ["git log (", "&&", "ls | | cat", "ls `id", "cat )"] {
        let err = Words::split(bad).unwrap_err();
        assert!(matches!(err, Error::Shell(_)), "{bad}: {err}");
    }

    for open in [r#"git log "unclosed"#, "git log 'unclosed", r#"echo "a\""#] {
        let err = Words::split(open).unwrap_err();
        assert!(
            matches!(err, Error::Shell(ref msg) if msg.contains("a quote is not closed")),
            "{open}: {err}"
        );
    }
}

#[test]
fn non_plain_shell_constructs_are_refused() {
    for form in [
        "ls | wc -l",
        "ls && pwd",
        "ls || pwd",
        "ls ; pwd",
        "ls\npwd",
        "ls > out.txt",
        "cat < in.txt",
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
        "cat <<'EOF'\nhi\nEOF",
        "# comment",
        "echo $HOME",
        "=git",
        "foo=bar",
    ] {
        let err = Words::split(form).unwrap_err();
        assert!(
            matches!(err, Error::Shell(ref msg) if msg == PLAIN),
            "{form}: {err}"
        );
    }

    for expands in [
        r#"grep "$N" f"#,
        r#"grep "${N}" f"#,
        r#"grep "$(pwd)" f"#,
        r#"grep "`id`" f"#,
    ] {
        let err = Words::split(expands).unwrap_err();
        assert!(matches!(err, Error::Expands), "{expands}: {err}");
    }
}

#[test]
fn trailing_dollar_in_double_quotes_passes_as_literal() {
    let words = Words::split(r#"grep -nE "Skipped: [0-9]+$" build.log"#).unwrap();
    assert_eq!(&*words, &["grep", "-nE", "Skipped: [0-9]+$", "build.log"]);
}

#[test]
fn windows_backslash_rule_allows_safe_regex_and_single_quotes() {
    let unix_space = Words::split_for(r"grep foo\ bar src/a.rs", System::Unix).unwrap();
    assert_eq!(&*unix_space, &["grep", "foo bar", "src/a.rs"]);

    for win_bad in [
        r"grep foo\ bar src/a.rs",
        r"cat dir\file.txt",
        r#"grep "a\$b" src/a.rs"#,
        r#"grep "a\`b" src/a.rs"#,
        r#"grep "a\"b" src/a.rs"#,
        r#"grep "a\\b" src/a.rs"#,
    ] {
        let err = Words::split_for(win_bad, System::Windows).unwrap_err();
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
            Words::split_for(both_ok, System::Unix).is_ok(),
            "unix: {both_ok}"
        );
        assert!(
            Words::split_for(both_ok, System::Windows).is_ok(),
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
