use super::*;
use crate::sessionworld::{repo, World, NOW};
use prw_core::githost::MockGitHost;
use prw_core::githost::{HostReview, Post, Posted, Wrote};
use prw_pr::picture::{Picture, Review};
use prw_store::check::Round;

const STALE: &str = "Checks ran against main@c0c0c0c; main is now b0b0b0b. Rebase on main and push so they run again.";
const FINDING: &str = "The total is wrong. Please add a test.";
const LOCK: &str = "reviewing: starting.";
const ASKS: &str = "CHANGES_REQUESTED";

fn rest(id: u64, by: &str, minute: u32, body: &str) -> HostReview {
    HostReview {
        id,
        by: Some(by.into()),
        state: ASKS.into(),
        body: body.into(),
        submitted: format!("2026-11-05T10:{minute:02}:00Z"),
        ..HostReview::default()
    }
}

fn node(id: u64, state: &str, body: &str) -> Post {
    Post {
        node: format!("PRR_{id}"),
        id: Some(id),
        by: Some("me".into()),
        state: state.into(),
        hidden: false,
        body: body.into(),
    }
}

fn picture(number: u64, mine: bool) -> Picture {
    Picture {
        key: format!("orders#{number}"),
        reviews: vec![Review {
            mine,
            ..Review::default()
        }],
        ..Picture::default()
    }
}

fn listed(host: &mut MockGitHost, number: u64, reviews: Vec<HostReview>) {
    host.expect_reviews()
        .withf(move |_, asked| *asked == prw_types::PrNumber::new(number))
        .returning(move |_, _| Ok(reviews.clone()));
}

fn nodes(host: &mut MockGitHost, reviews: Vec<Post>) {
    host.expect_posted().returning(move |_, _| {
        Ok(Posted {
            reviews: reviews.clone(),
            comments: Vec::new(),
        })
    });
}

fn dismissed(host: &mut MockGitHost, number: u64, id: &'static str) {
    host.expect_dismiss()
        .withf(move |_, asked, review, message| {
            *asked == prw_types::PrNumber::new(number)
                && review == id
                && message == format!("released: {GONE}")
        })
        .times(1)
        .returning(|_, _, _, _| Wrote::Done(String::new()));
}

fn sweep(world: &mut World, guard: &OldGuard, found: &mut Vec<Picture>) {
    let state_dir = world.state_dir();
    let repos = [repo()];
    let mut round = Round {
        state_dir: &state_dir,
        conn: &mut world.conn,
        registry: &world.reg,
        now: NOW,
        settings: prw_core::config::Settings::of(&state_dir),
        auto_work: prw_store::check::AutoWork {
            fix: false,
            push: false,
        },
        auto_branch: prw_store::check::AutoBranch {
            merge: false,
            rebase: false,
        },
        repos: &repos,
        failed: &[],
        cut_prs: &[],
        left_behind: Vec::new(),
        main_shas: Round::no_shas(),
        jira_me: None,
        jira_updated: None,
        pictures: &(),
        found,
    };
    guard.sweep(&mut round);
}

#[test]
fn the_first_check_releases_a_standing_hold_folds_it_away_and_does_it_once() {
    let node = |id: u64, login: &str| Post {
        by: Some(login.into()),
        ..node(id, "DISMISSED", STALE)
    };
    for login in ["me", "Me"] {
        let mut world = World::new("old-guard-once");
        let mut host = MockGitHost::new();
        listed(
            &mut host,
            80,
            vec![rest(8002, login, 1, STALE), rest(8003, "vic", 2, STALE)],
        );
        nodes(&mut host, vec![node(8002, login), node(8003, "vic")]);
        dismissed(&mut host, 80, "8002");
        host.expect_minimize()
            .withf(|_, id| id == "PRR_8002")
            .times(1)
            .returning(|_, _| Wrote::Done(String::new()));
        let guard = OldGuard::of(&host);
        let mut found = vec![picture(80, true)];
        let ((), said) = log::captured(|| sweep(&mut world, &guard, &mut found));
        assert!(
            said.iter().any(|line| {
                line
            == "orders PR 80: released from the update (the Stale-main guard left pr-watch): 8002"
            }),
            "{said:?}"
        );
        assert!(
            said.iter()
                .any(|line| line == "orders PR 80: folded away 1 released hold"),
            "{said:?}"
        );
        sweep(&mut world, &guard, &mut found);
    }
}

#[test]
fn it_dismisses_only_the_guards_own_standing_hold() {
    let mut world = World::new("old-guard-own");
    let mut host = MockGitHost::new();
    listed(&mut host, 80, vec![rest(8001, "me", 1, STALE)]);
    listed(
        &mut host,
        83,
        vec![rest(8301, "me", 1, FINDING), rest(8302, "me", 2, STALE)],
    );
    listed(
        &mut host,
        84,
        vec![rest(8401, "me", 1, STALE), rest(8402, "me", 2, LOCK)],
    );
    listed(&mut host, 85, vec![rest(8501, "me", 1, FINDING)]);
    nodes(&mut host, Vec::new());
    dismissed(&mut host, 80, "8001");
    let guard = OldGuard::of(&host);
    let mut found = vec![
        picture(80, true),
        picture(82, false),
        picture(83, true),
        picture(84, true),
        picture(85, true),
    ];
    sweep(&mut world, &guard, &mut found);
}

mod random_texts {
    use proptest::prelude::*;
    use testkit::Texts;

    use super::super::OldGuard;

    proptest! {
        #[test]
        fn a_review_body_is_asked_if_it_is_an_old_guard_note_without_stopping(
            body in Texts::new()
                .pieces(&[
                    "Checks ran against ", "main@c0c0c0c;", "@c0c0c0c", "c0c0c0c.", "The branch conflicts with ", "(now ", "so no checks have run on ", "Checks have not run on ", " against ", " yet.",
                    "<!-- pr-watch:stale-main ", " -->", "c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0", "\u{e9}", "\u{65e5}", " ",
                ])
                .samples(&[
                    "Checks ran against main@c0c0c0c; main is now b0b0b0b. Rebase on main and push so they run again.",
                    "The branch conflicts with main (now b0b0b0b), so no checks have run on a1a1a1a. Rebase.",
                    "Checks have not run on a1a1a1a against main@c0c0c0c yet. Wait.",
                    "x <!-- pr-watch:stale-main c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0 --> y",
                    "Checks ran against \u{e9}c0c0c0c; main is now b0b0b0b. Rebase on main and push so they run again.",
                ])
                .strategy()
        ) {
            let _ = OldGuard::is_guard_ask(&body);
            let _ = OldGuard::is_note(&body);
        }
    }
}

#[test]
fn a_note_whose_sha_has_a_letter_of_two_bytes_in_front_of_it_is_not_a_guard_note() {
    assert!(!OldGuard::is_guard_ask(
        "Checks ran against \u{e9}c0c0c0c; main is now b0b0b0b. Rebase on main and push so they run again."
    ));
}
