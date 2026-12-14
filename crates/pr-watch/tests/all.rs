use std::collections::BTreeSet;
use std::path::Path;

use prw_action::action::Word;
use testkit::{sibling_bin, Sandbox};

const PR_WATCH: &str = env!("CARGO_BIN_EXE_pr-watch");

const ALLOWED: [&str; 17] = [
    "review",
    "review-now",
    "review-mine",
    "review-stop",
    "queue-order",
    "auto-review-hours",
    "waiting",
    "merge-after",
    "report",
    "libfile",
    "config",
    "writing",
    "jira",
    "read",
    "guard",
    "event",
    "version",
];

fn tokens(text: &str) -> BTreeSet<&str> {
    text.split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '-')
        .filter(|word| !word.is_empty())
        .collect()
}

#[test]
fn pr_watch_lists_only_review_and_shared_words_and_refuses_others() {
    let sandbox = Sandbox::new(PR_WATCH);
    let help = sandbox.prw(&["--help"]);
    assert_eq!(help.code, 0, "stderr: {}", help.err);
    let words = tokens(&help.out);
    for word in ALLOWED {
        assert!(words.contains(word), "missing {word} in:\n{}", help.out);
        let one = sandbox.prw(&[word, "--help"]);
        assert_eq!(one.code, 0, "{word} --help failed: {}", one.err);
    }
    for blocked in [
        "checkout",
        "claim-ticket",
        "serve",
        "window",
        "conflicts-solved",
        "ack",
        "open",
        "step",
        "ask",
        "ticket-draft",
        "press",
        "install",
    ] {
        assert!(
            !words.contains(blocked),
            "unexpected {blocked} in:\n{}",
            help.out
        );
    }
    for call in [
        &["checkout"][..],
        &["claim-ticket"],
        &["serve"],
        &["open"],
        &["step"],
        &["jira", "comment", "K-1", "hi"],
        &["read", "card", "o/r#1"],
        &["read", "ticket", "K-1"],
    ] {
        let out = sandbox.prw(call);
        assert_ne!(out.code, 0, "{call:?} unexpectedly succeeded:\n{}", out.out);
    }
}

#[test]
fn ticket_workflow_lists_every_prior_prw_word() {
    let binary = sibling_bin(Path::new(PR_WATCH), "ticket-workflow", "ticket-workflow");
    let sandbox = Sandbox::new(binary.to_str().expect("utf-8 binary path"));
    let help = sandbox.prw(&["--help"]);
    assert_eq!(help.code, 0, "stderr: {}", help.err);
    let words = tokens(&help.out);
    for word in Word::ALL {
        if word.listed() {
            assert!(
                words.contains(word.as_str()),
                "missing {} in:\n{}",
                word.as_str(),
                help.out
            );
        }
    }
}

#[test]
fn pr_watch_handles_git_credential_while_keeping_it_unlisted() {
    let s = Sandbox::new(PR_WATCH);
    s.github_token("ghe.example.com", Some("ghe-secret"));

    let help = s.prw(&["--help"]);
    assert_eq!(help.code, 0, "stderr: {}", help.err);
    assert!(
        !tokens(&help.out).contains("git-credential"),
        "unexpected git-credential in:\n{}",
        help.out
    );

    let get = s.prw_with(
        &[],
        "protocol=https\nhost=ghe.example.com\n\n",
        &["git-credential", "get"],
    );
    assert_eq!(get.code, 0, "stderr: {}", get.err);
    assert_eq!(get.out, "username=x-access-token\npassword=ghe-secret\n");

    for args in [
        &["git-credential", "get"][..],
        &["git-credential", "store"],
        &["git-credential", "erase"],
    ] {
        let run = s.prw_with(&[], "protocol=https\nhost=unknown.example.com\n\n", args);
        assert_eq!(run.code, 0, "args={args:?} stderr={}", run.err);
        assert_eq!(run.out, "");
    }
}

#[test]
fn pr_watch_read_usage_names_form_arguments() {
    let sandbox = Sandbox::new(PR_WATCH);
    let out = sandbox.prw(&["read", "pr", "ops", "333", "range"]);
    assert_eq!(out.code, 2, "stderr: {}", out.err);
    assert!(
        out.err.contains("range <old> <new>"),
        "stderr missing range arguments:\n{}",
        out.err
    );
}
