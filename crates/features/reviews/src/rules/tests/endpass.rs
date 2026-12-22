use prw_core::githost::Thread;
use prw_pr::mustupdate::MustUpdate;
use prw_pr::readat::ReadAt;

use super::*;

const TITLE_ONLY: &str = "One ask on the title.\n\nTitle: name the ticket.";

fn title_request() -> EndHostSnap {
    EndHostSnap {
        verdict: "request".into(),
        note: Some(TITLE_ONLY.into()),
        threads: Vec::new(),
        to_default: true,
        me: "me".into(),
        must_update: None,
    }
}

fn host_ready(snap: EndHostSnap) -> Result<(), Failure> {
    let read = ReadAt::of("aaaa111".parse().ok(), 1, snap).unwrap();
    EndPassRule::check_host_ready(&read, "orders#1")
}

#[test]
fn end_ready_head_pinning_and_validation() {
    let local = EndLocalSnap {
        claim_head: "aaaa111".into(),
        plan_empty: false,
        level_refusal: None,
    };
    let good_local = ReadAt::of("aaaa111".parse().ok(), 1, local).unwrap();
    assert!(EndPassRule::check_local_ready(&good_local, "orders#1").is_ok());

    let wrong_head = ReadAt::of("bbbb222".parse().ok(), 1, good_local.value).unwrap();
    let err = EndPassRule::check_local_ready(&wrong_head, "orders#1").unwrap_err();
    assert!(err.line.contains("--head aaaa111"), "{}", err.line);

    let host = EndHostSnap {
        verdict: "approve".into(),
        note: None,
        threads: Vec::new(),
        to_default: true,
        must_update: None,
        me: "me".into(),
    };
    let good_host = ReadAt::of("aaaa111".parse().ok(), 1, host).unwrap();
    assert!(EndPassRule::check_host_ready(&good_host, "orders#1").is_ok());

    let off_default = ReadAt::of(
        "aaaa111".parse().ok(),
        1,
        EndHostSnap {
            to_default: false,
            ..good_host.value
        },
    )
    .unwrap();
    assert!(EndPassRule::check_host_ready(&off_default, "orders#1").is_err());

    assert!(EndPassRule::validate_ask(true, "approve", false).is_err());
    assert!(EndPassRule::validate_ask(true, "none", false).is_ok());
    assert!(!EndPassRule::decide_ask_state("orders#1", true, true, false).unwrap());
    assert!(EndPassRule::decide_ask_state("orders#1", false, true, false).is_err());
    assert!(EndPassRule::decide_ask_state("orders#1", false, true, true).unwrap());
}

#[test]
fn only_an_approval_waits_for_a_branch_that_must_be_updated_first() {
    let said = |verdict: &str, must_update| {
        let snap = EndHostSnap {
            verdict: verdict.into(),
            note: None,
            threads: Vec::new(),
            to_default: true,
            must_update,
            me: "me".into(),
        };
        let read = ReadAt::of("aaaa111".parse().ok(), 1, snap).unwrap();
        EndPassRule::check_host_ready(&read, "orders#1").map_err(|failure| failure.line)
    };
    for (why, words) in [
        (MustUpdate::Conflicts, "conflicts with main"),
        (MustUpdate::StaleMainRed, "has a red Stale main check"),
    ] {
        assert_eq!(
            said("approve", Some(why)),
            Err(format!(
                "orders#1: the branch {words}: no approval before it is updated: end with --verdict comment and say so in the note"
            ))
        );
        for verdict in ["comment", "request", "none"] {
            assert_eq!(said(verdict, Some(why)), Ok(()), "{verdict}, {words}");
        }
    }
    assert_eq!(said("approve", None), Ok(()));
}

#[test]
fn triage_note_approval_hold_and_resolved_strip() {
    assert_eq!(
        EndPassRule::framed("abc1234def", false, "Fixed.\n"),
        "**Triage: head `abc1234`.** Nothing outstanding.\n\nFixed."
    );
    assert!(EndPassRule::holds_approval(
        Some("**Spec:**\n- missing guard"),
        &[]
    ));
    assert!(!EndPassRule::holds_approval(
        Some("**Other reviewers:**\n- question"),
        &[]
    ));
    assert_eq!(
        EndPassRule::no_approval(false, None, "comment", false),
        Some("Base is not the default branch: no approval")
    );
}

#[test]
fn an_ending_is_open_once_it_ended_failed_or_was_abandoned_past_its_limit() {
    assert!(EndPassRule::is_open_ending("end", 100, 60, 100));
    assert!(EndPassRule::is_open_ending("fail", 100, 60, 100));
    assert!(!EndPassRule::is_open_ending("run", 100, 60, 150));
    assert!(!EndPassRule::is_open_ending("run", 100, 60, 160));
    assert!(EndPassRule::is_open_ending("run", 100, 60, 161));
}

#[test]
fn a_comments_only_pass_keeps_its_levels_answer_whatever_the_base() {
    assert_eq!(EndPassRule::no_approval(true, None, "comment", false), None);
    assert_eq!(EndPassRule::no_approval(false, None, "comment", true), None);
}

#[test]
fn the_note_says_nothing_outstanding_only_when_it_lists_no_open_head() {
    let quiet = EndPassRule::note_body("aaaa1112222", &[], "me", "All good");
    assert!(quiet.contains("Nothing outstanding."), "{quiet}");
    for listed in ["Spec: rename the helper", "Other reviewers: bob asked"] {
        let open = EndPassRule::note_body("aaaa1112222", &[], "me", listed);
        assert!(!open.contains("Nothing outstanding."), "{open}");
    }
}

#[test]
fn a_request_is_refused_when_asks_on_the_title_are_all_that_is_open() {
    for note in [
        TITLE_ONLY,
        "Two asks on the title.",
        "2 asks on the title",
        "**One ask on the title.**",
        "One ask on the description.",
        "**Triage: head `aaaa111`.**\n\nOne ask on the title.",
        "One ask on the title.\n\n**Other reviewers:**\n- bob asked for an enum",
    ] {
        let refusal = host_ready(EndHostSnap {
            note: Some(note.into()),
            ..title_request()
        })
        .expect_err(note);
        assert!(
            refusal.line.contains("--verdict comment"),
            "{}",
            refusal.line
        );
    }
}

#[test]
fn a_request_stands_when_more_than_the_title_is_open_or_the_pr_is_stacked() {
    let mine = Thread {
        id: "t1".into(),
        resolved_by: None,
        outdated: false,
        place: "src/a.rs:4".into(),
        link: String::new(),
        urls: Vec::new(),
        comments: vec![("me".into(), "Rename this.".into())],
    };
    let noted = |note: &str| EndHostSnap {
        note: Some(note.into()),
        ..title_request()
    };
    for (case, snap) in [
        (
            "a thread of yours is open",
            EndHostSnap {
                threads: vec![mine],
                ..title_request()
            },
        ),
        (
            "a stacked PR",
            EndHostSnap {
                to_default: false,
                ..title_request()
            },
        ),
        (
            "a spec ask",
            noted("One ask on the title.\n\n**Spec:**\n- Answer the timeout question."),
        ),
        ("another ask", noted("One ask on the tests.")),
        (
            "an ask beside the title's",
            noted("One ask on the title and one on the tests."),
        ),
        (
            "no note",
            EndHostSnap {
                note: None,
                ..title_request()
            },
        ),
    ] {
        assert!(host_ready(snap).is_ok(), "{case}");
    }
}
