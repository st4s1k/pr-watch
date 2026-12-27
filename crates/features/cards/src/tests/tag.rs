use prw_core::config::Settings;
use prw_pr::lockline::Lock;
use prw_pr::picture::{MainDiff, Picture, Review, StaleMain};
use prw_pr::pr::Pr;
use prw_types::CommitSha;
use serde_json::json;

use super::Tag;
use crate::card::Card;
use crate::onecard::card;
use crate::section::Section;

fn sha(ch: &str) -> CommitSha {
    ch.repeat(40).parse().unwrap()
}

fn review(mine: bool, state: &str, lock: Option<Lock>) -> Review {
    Review {
        by: String::new(),
        state: state.into(),
        head: None,
        mine,
        by_a_person: false,
        url: String::new(),
        at: String::new(),
        lock,
    }
}

#[test]
fn approved_draft_and_not_reviewed_have_no_tag() {
    for section in [Section::Approved, Section::Draft, Section::NotReviewed] {
        let c = card(Pr::InReview, "", Picture::default());
        assert_eq!(Tag::of(&c, section), None);
    }
}

#[test]
fn review_requested_tags_only_when_auto_review_is_on() {
    let mut pic = Picture::default();
    pic.flags.review_requested = true;
    let mut auto = card(Pr::InReview, "", pic.clone());
    auto.review.by_itself = true;
    assert_eq!(
        Tag::of(&auto, Section::ReviewRequested).map(Tag::json),
        Some(json!({"words": "Auto review", "tone": "muted"}))
    );

    let mut running = card(Pr::InReview, "", pic.clone());
    running.review.by_itself = true;
    running.review.note.background = Some(prw_answers::reviewnote::BackgroundNote {
        phase: "reviewing".into(),
        ..prw_answers::reviewnote::BackgroundNote::default()
    });
    assert_eq!(
        Tag::of(&running, Section::ReviewRequested).map(Tag::json),
        Some(json!({"words": "Reviewing", "tone": "blue"}))
    );

    let manual = card(Pr::InReview, "", pic);
    assert_eq!(Tag::of(&manual, Section::ReviewRequested), None);

    auto.review.note.not_started = Some("from the next push (repo just added)".into());
    assert_eq!(Tag::of(&auto, Section::ReviewRequested), None);
}

fn starts_with(name: &str, auto: &serde_json::Value, repo_on: bool) -> bool {
    let dir = std::env::temp_dir().join(format!("prw-cards-auto-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let state_dir = prw_types::statedir::StateDir::new(dir.clone());
    Settings::put(&state_dir, &["auto_review"], auto.clone()).unwrap();
    let repos = json!([{"name": "orders", "auto_review": repo_on}]);
    Settings::put(&state_dir, &["repos"], repos).unwrap();
    let pic = Picture {
        author: "ann".into(),
        size: 500,
        ..Picture::default()
    };
    let conn = prw_store::store::open(std::path::Path::new(":memory:")).unwrap();
    let settings = Settings::of(&state_dir);
    let auto = prw_settings::prauto::PrAuto::of(&conn, &settings, "orders#1", &pic.author, false);
    let starts = Card::starts_by_itself(&settings, auto, &pic);
    std::fs::remove_dir_all(dir).unwrap();
    starts
}

#[test]
fn a_review_starts_by_itself_where_auto_review_takes_the_pr() {
    assert!(starts_with("on", &json!({"on": true}), true));
}

#[test]
fn a_repo_with_auto_review_off_starts_no_review() {
    assert!(!starts_with("repo-off", &json!({"on": true}), false));
}

#[test]
fn auto_review_off_everywhere_starts_no_review() {
    assert!(!starts_with("all-off", &json!({"on": false}), true));
}

#[test]
fn a_pr_over_the_size_limit_starts_no_review() {
    let auto = json!({"on": true, "max_lines": 100});
    assert!(!starts_with("too-big", &auto, true));
}

#[test]
fn a_stop_at_the_head_does_not_say_new_commits() {
    let pic = Picture {
        head: Some(sha("a")),
        ..Picture::default()
    };
    let mut c = card(Pr::InReview, "", pic);
    c.review.pass_head = sha("b").to_string();
    assert_eq!(Tag::of(&c, Section::InReview), Some(Tag::NewCommits));
    c.review.stops = vec!["the session stopped answering".into()];
    assert_ne!(Tag::of(&c, Section::InReview), Some(Tag::NewCommits));
}

#[test]
fn in_review_tags_follow_priority_order() {
    let pic = Picture {
        head: Some(sha("a")),
        flags: prw_pr::picture::PrFlags {
            review_requested: true,
            ..Default::default()
        },
        checks: prw_pr::picture::Checks {
            failing: 1,
            ..Default::default()
        },
        reviews: vec![review(
            true,
            "CHANGES_REQUESTED",
            Some(Lock {
                step: 2,
                of: 6,
                name: "Code".into(),
                ..Lock::default()
            }),
        )],
        ..Picture::default()
    };

    let mut c = card(Pr::InReview, "", pic);
    c.review.note.background = Some(prw_answers::reviewnote::BackgroundNote {
        activity: prw_answers::reviewnote::BackgroundActivity {
            asking: true,
            ..prw_answers::reviewnote::BackgroundActivity::default()
        },
        ..prw_answers::reviewnote::BackgroundNote::default()
    });
    c.review.note.queued = Some(prw_answers::reviewnote::QueuedNote {
        place: Some(1),
        ..prw_answers::reviewnote::QueuedNote::default()
    });
    c.review.offered = Some(sha("a").to_string());
    c.review.stopped = Some(sha("a").to_string());
    c.review.pass_head = sha("b").to_string();

    assert_eq!(Tag::of(&c, Section::InReview), Some(Tag::AsksYou));

    c.review.note.background.as_mut().unwrap().activity.asking = false;
    assert_eq!(Tag::of(&c, Section::InReview), Some(Tag::Reviewing));

    c.review.note.background = None;
    c.pic.reviews.clear();
    assert_eq!(Tag::of(&c, Section::InReview), Some(Tag::Queued));

    c.review.note.queued = None;
    assert_eq!(Tag::of(&c, Section::InReview), Some(Tag::Stopped));

    c.review.stopped = None;
    assert_eq!(Tag::of(&c, Section::InReview), Some(Tag::ReadyToApprove));

    c.review.offered = None;
    assert_eq!(Tag::of(&c, Section::InReview), Some(Tag::AskedAgain));

    c.pic.flags.review_requested = false;
    assert_eq!(Tag::of(&c, Section::InReview), Some(Tag::NewCommits));

    c.review.pass_head.clear();
    assert_eq!(Tag::of(&c, Section::InReview), Some(Tag::ChangesAsked));

    c.pic.checks.failing = 0;
    assert_eq!(Tag::of(&c, Section::InReview), Some(Tag::NothingFound));
}

#[test]
fn an_offered_review_is_ready_to_approve_only_while_the_branch_needs_no_update() {
    let tag = |conflicts: bool, stale_main: &str| {
        let pic = Picture {
            head: Some(sha("a")),
            main_diff: MainDiff {
                conflicts,
                ..MainDiff::default()
            },
            stale_main: Some(StaleMain {
                state: stale_main.into(),
                ..StaleMain::default()
            }),
            ..Picture::default()
        };
        let mut c = card(Pr::InReview, "", pic);
        c.review.offered = Some(sha("a").to_string());
        Tag::of(&c, Section::InReview)
    };
    assert_eq!(tag(false, "green"), Some(Tag::ReadyToApprove));
    assert_eq!(tag(true, "green"), Some(Tag::ChangesAsked));
    assert_eq!(tag(false, "red"), Some(Tag::ChangesAsked));
}

#[test]
fn a_quiet_review_is_all_handled_or_nothing_found_both_muted() {
    let quiet = |found: bool, resolved: u32| {
        let pic = Picture {
            key: "acme-orders#203".into(),
            my_resolved: resolved,
            ..Picture::default()
        };
        let mut c = card(Pr::InReview, "", pic);
        c.review.found_in_runs = u64::from(found);
        Tag::of(&c, Section::InReview).map(Tag::json)
    };
    let handled = Some(json!({"words": "All handled", "tone": "muted"}));
    assert_eq!(quiet(true, 0), handled);
    assert_eq!(quiet(false, 2), handled);
    assert_eq!(
        quiet(false, 0),
        Some(json!({"words": "Nothing found", "tone": "muted"}))
    );
}

#[test]
fn two_stopped_runs_show_stopped_even_without_stopped_note() {
    let mut c = card(Pr::InReview, "", Picture::default());
    c.review.stops = vec!["timed out".into(), "usage limit".into()];
    assert_eq!(Tag::of(&c, Section::InReview), Some(Tag::Stopped));
}

#[test]
fn a_standing_stopped_lock_is_neither_reviewing_nor_changes_asked() {
    let lock = prw_pr::lockline::of(
        "**Stopped at step 3** · aaaaaaa · stopped 11:00 UTC  \nAI usage limit.",
    );
    let pic = Picture {
        head: Some(sha("a")),
        reviews: vec![review(true, "CHANGES_REQUESTED", lock)],
        ..Picture::default()
    };
    let c = card(Pr::InReview, "", pic);
    assert_eq!(Tag::live_lock(&c), None);
    let tag = Tag::of(&c, Section::InReview);
    assert!(
        !matches!(tag, Some(Tag::ChangesAsked | Tag::Reviewing)),
        "{tag:?}"
    );
}

#[test]
fn a_standing_finished_own_lock_is_not_live_and_does_not_stay_reviewing() {
    let lock = prw_pr::lockline::of("**Reviewed** aaaaaaa · finished 11:00 UTC");
    let pic = Picture {
        head: Some(sha("a")),
        reviews: vec![review(true, "CHANGES_REQUESTED", lock)],
        ..Picture::default()
    };
    let mut c = card(Pr::InReview, "", pic);
    c.review.offered = Some(sha("a").to_string());
    assert_eq!(Tag::live_lock(&c), None);
    assert_eq!(Tag::of(&c, Section::InReview), Some(Tag::ReadyToApprove));
}

#[test]
fn a_running_own_lock_superseded_by_a_newer_verdict_is_not_live() {
    let running = prw_pr::lockline::of("**Reviewing** · step 2 of 6, Code");
    let plain = Picture {
        head: Some(sha("a")),
        reviews: vec![
            review(true, "CHANGES_REQUESTED", running.clone()),
            review(true, "CHANGES_REQUESTED", None),
        ],
        ..Picture::default()
    };
    let plain_card = card(Pr::InReview, "", plain);
    assert_eq!(Tag::live_lock(&plain_card), None);
    assert_eq!(
        Tag::of(&plain_card, Section::InReview),
        Some(Tag::ChangesAsked)
    );

    let dismissed = Picture {
        head: Some(sha("a")),
        reviews: vec![
            review(true, "CHANGES_REQUESTED", running),
            review(true, "DISMISSED", None),
        ],
        ..Picture::default()
    };
    let mut dismissed_card = card(Pr::InReview, "", dismissed);
    dismissed_card.review.offered = Some(sha("a").to_string());
    assert_eq!(Tag::live_lock(&dismissed_card), None);
    assert_eq!(
        Tag::of(&dismissed_card, Section::InReview),
        Some(Tag::ReadyToApprove)
    );
}
