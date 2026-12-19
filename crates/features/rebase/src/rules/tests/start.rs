use prw_types::CommitSha;

use crate::rules::start::{ParsedStart, StartRule};

#[test]
fn parses_and_formats_start_note() {
    let onto: CommitSha = "aaaa111".parse().unwrap();
    let note = StartRule::format_note("bbbb222", &onto, "refs/remotes/origin/main");
    assert_eq!(note, "bbbb222 aaaa111 refs/remotes/origin/main");
    assert_eq!(
        StartRule::parse(&note),
        Some(ParsedStart {
            head: "bbbb222".into(),
            onto: "aaaa111".into(),
            upstream: "refs/remotes/origin/main".into(),
        })
    );
    assert_eq!(StartRule::parse("only two"), None);
}

#[test]
fn extracts_base_and_checks_if_base_moved() {
    assert_eq!(StartRule::base("refs/remotes/origin/main"), Some("main"));
    assert_eq!(
        StartRule::base("refs/remotes/origin/feat/one"),
        Some("feat/one")
    );
    assert_eq!(StartRule::base("main"), None);

    let same: CommitSha = "aaaa111".parse().unwrap();
    let moved: CommitSha = "cccc333".parse().unwrap();
    assert!(!StartRule::base_moved(Some(&same), "aaaa111"));
    assert!(StartRule::base_moved(Some(&moved), "aaaa111"));
    assert!(StartRule::base_moved(None, "aaaa111"));
}
