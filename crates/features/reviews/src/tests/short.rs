use super::*;

#[test]
fn a_comment_of_the_same_run_is_posted_already_and_one_of_another_run_is_not() {
    let left = Left::read(r#"{"id":"7001","run":1700}"#);
    assert!(left.is_of(1700));
    assert!(!left.is_of(1800));
}

#[test]
fn a_bare_id_is_a_comment_of_no_run_and_a_pass_with_no_run_repeats_nothing() {
    let left = Left::read("7001");
    assert_eq!(left.id, "7001");
    assert!(!left.is_of(0) && !left.is_of(1700));
}

#[test]
fn the_record_reads_back_what_was_written() {
    let left = Left::read(
        &Left {
            id: "7002".into(),
            run: 42,
        }
        .text(),
    );
    assert_eq!((left.id.as_str(), left.run), ("7002", 42));
}

#[test]
fn recheck_lines_with_rebased_head_names_git_range_diff_and_no_git_fetch() {
    let repo = Repo {
        repo: "acme/orders".into(),
        name: "orders".into(),
        host: String::new(),
        me: "me".into(),
        folder: String::new(),
    };
    let pr = PrKey::new("acme-orders", 192);
    let lines =
        crate::PrivateReview::recheck_lines(&repo, &pr, "main", "9ef10c3", "abe13d0", false, false);
    let text = lines.join("\n");
    assert!(text.contains("git range-diff"), "{text}");
    assert!(!text.contains("git fetch"), "{text}");
}
