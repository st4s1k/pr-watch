use prw_core::githost::Edit;
use prw_core::session::Kind;
use prw_pr::prchange::Reviewers;

use super::*;

#[test]
fn work_session_cannot_change_reviewers_and_fix_cannot_set_base() {
    let reviewers = Reviewers {
        add: vec!["alice".into()],
        remove: Vec::new(),
    };
    let err = PrEditRule::plan(
        "o#1",
        AskerKind::Ours(Kind::Build),
        &Edit::default(),
        &reviewers,
        false,
        None,
    )
    .err()
    .unwrap()
    .line;
    assert!(err.contains("never changes reviewers"), "{err}");

    let base_edit = Edit {
        base: Some("other".into()),
        ..Edit::default()
    };
    assert_eq!(
        PrEditRule::no_base(AskerKind::Ours(Kind::Fix)),
        Some("a fix session never sets the base")
    );
    assert_eq!(
        PrEditRule::no_base(AskerKind::Yours),
        Some("only PR Watch's build session sets the base")
    );

    let err = PrEditRule::plan(
        "o#1",
        AskerKind::Ours(Kind::Build),
        &base_edit,
        &Reviewers::default(),
        false,
        Some(12),
    )
    .err()
    .unwrap()
    .line;
    assert!(err.starts_with("#12 merged"), "{err}");
}

#[test]
fn chat_splits_base_out_of_edit_and_session_keeps_base_in_edit() {
    let both = Edit {
        title: Some("New".into()),
        base: Some("other".into()),
        body_file: None,
    };
    let chat_plan = PrEditRule::plan(
        "o#1",
        AskerKind::Chat,
        &both,
        &Reviewers::default(),
        false,
        None,
    )
    .unwrap();
    assert_eq!(chat_plan.host_edit.base, None);
    assert_eq!(chat_plan.chat_base.as_deref(), Some("other"));
    assert!(chat_plan.closes_findings);

    let session_plan = PrEditRule::plan(
        "o#1",
        AskerKind::Ours(Kind::Build),
        &both,
        &Reviewers::default(),
        false,
        None,
    )
    .unwrap();
    assert_eq!(session_plan.host_edit.base.as_deref(), Some("other"));
    assert_eq!(session_plan.chat_base, None);
    assert!(!session_plan.closes_findings);
}

#[test]
fn missing_body_file_refused_and_first_difference_reports_line() {
    let edit = Edit {
        body_file: Some("/no/such/file.md".into()),
        ..Edit::default()
    };
    let err = PrEditRule::plan(
        "o#1",
        AskerKind::Chat,
        &edit,
        &Reviewers::default(),
        false,
        None,
    )
    .err()
    .unwrap()
    .line;
    assert!(err.contains("--body-file is no file"), "{err}");
    assert_eq!(PrEditRule::first_difference("a\nb", "a\nc"), Some(2));
    assert_eq!(PrEditRule::first_difference("a\r\n", "a"), None);
    assert!(PrEditRule::written_line("o#1", Some("a\nb"), Some("a\nc")).contains("line 2"));
}

#[test]
fn an_edit_names_each_part_it_asks_for_and_only_those() {
    let reviewers = Reviewers {
        add: vec!["alice".into()],
        remove: Vec::new(),
    };
    let title_and_base = Edit {
        title: Some("New title".into()),
        base: Some("release".into()),
        ..Edit::default()
    };
    assert_eq!(
        PrEditRule::named(&title_and_base, &reviewers),
        "title, base, reviewers"
    );
    let body_only = Edit {
        body_file: Some("body.md".into()),
        ..Edit::default()
    };
    assert_eq!(
        PrEditRule::named(&body_only, &Reviewers::default()),
        "description"
    );
}

#[test]
fn an_edit_that_asks_for_nothing_is_refused_and_one_reviewer_is_enough() {
    assert!(PrEditRule::validate_request(&Edit::default(), &Reviewers::default()).is_err());
    let reviewers = Reviewers {
        add: Vec::new(),
        remove: vec!["bob".into()],
    };
    assert!(PrEditRule::validate_request(&Edit::default(), &reviewers).is_ok());
    let title = Edit {
        title: Some("New title".into()),
        ..Edit::default()
    };
    assert!(PrEditRule::validate_request(&title, &Reviewers::default()).is_ok());
}
