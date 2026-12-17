use prw_core::githost::MockGitHost;
use prw_core::githost::{MergedReview, Wrote};
use prw_pr::picture::{Picture, Review, Thread};
use prw_pr::pr::Pr;

use crate::world::World;

use super::*;

const NOW: i64 = 20_000 * 86_400;

fn on_ticket(head: &str, ticket: &str) -> Picture {
    Picture {
        head: head.parse().ok(),
        ticket: ticket.parse().ok(),
        ..Picture::default()
    }
}

fn review(by: &str, state: &str, head: &str) -> Review {
    Review {
        by: by.into(),
        state: state.into(),
        head: head.parse().ok(),
        ..Review::default()
    }
}

fn thread(by: &str, answered: bool) -> Thread {
    Thread {
        by: by.into(),
        answered,
        ..Thread::default()
    }
}

fn pushed(head: &str) -> Picture {
    Picture {
        head: head.parse().ok(),
        reviews: vec![
            review("ann", "APPROVED", "0000111"),
            review("bob", "COMMENTED", "0000111"),
            review("cat", "COMMENTED", "0000111"),
            review("dan", "CHANGES_REQUESTED", "aaaa001"),
            review("me", "COMMENTED", "0000111"),
        ],
        threads: vec![thread("bob", false), thread("cat", true)],
        ..Picture::default()
    }
}

fn reviewed_merged_prs() -> MockGitHost {
    let mut reads = MockGitHost::new();
    reads.expect_merged_reviews().returning(|_, _| {
        Ok(vec![MergedReview {
            author: "carl".parse().ok(),
            reviewers: ["bob", "ann", "ci[bot]", "me", "carl"]
                .map(|s| s.parse().unwrap())
                .to_vec(),
        }])
    });
    reads
}

fn asks(writes: &mut MockGitHost, number: u64, login: &'static str) {
    writes
        .expect_request_reviewers()
        .withf(move |_, asked, logins| {
            *asked == prw_types::PrNumber::new(number) && logins == [login.parse().unwrap()]
        })
        .times(1)
        .returning(|_, _, _| Wrote::Done(String::new()));
}

fn run(world: &mut World, writes: &MockGitHost, reads: &MockGitHost) {
    let mut account = MockGitHost::new();
    account
        .expect_login()
        .returning(|_| Ok("me".parse().unwrap()));
    Ask::run(&mut world.ctx(NOW), writes, reads, Some(&account)).unwrap();
}

#[test]
fn a_new_pr_with_nobody_asked_asks_one_reviewer_once() {
    let mut world = World::new("ask-once");
    world.ticket_session("ORD-5");
    world.ticket_session("ORD-6");
    world.pr("orders#167", Pr::InReview, on_ticket("a000167", "ORD-5"));
    let requested = Picture {
        requested: vec!["ann".into()],
        ..on_ticket("a000169", "ORD-6")
    };
    world.pr("orders#169", Pr::InReview, requested);
    let (mut writes, reads) = (MockGitHost::new(), reviewed_merged_prs());
    asks(&mut writes, 167, "ann");
    run(&mut world, &writes, &reads);
    run(&mut world, &writes, &reads);
}

#[test]
fn the_next_pr_asks_the_next_reviewer_in_turn() {
    let mut world = World::new("ask-in-turn");
    world.ticket_session("ORD-5");
    world.ticket_session("ORD-6");
    world.pr("orders#167", Pr::InReview, on_ticket("a000167", "ORD-5"));
    let (mut writes, reads) = (MockGitHost::new(), reviewed_merged_prs());
    asks(&mut writes, 167, "ann");
    run(&mut world, &writes, &reads);
    world.pr("orders#168", Pr::InReview, on_ticket("a000168", "ORD-6"));
    asks(&mut writes, 168, "bob");
    run(&mut world, &writes, &reads);
}

#[test]
fn after_a_push_a_teammate_whose_comments_are_answered_is_asked_once() {
    let mut world = World::new("ask-again");
    world.pr("orders#167", Pr::InReview, pushed("aaaa001"));
    let (mut writes, reads) = (MockGitHost::new(), MockGitHost::new());
    for login in ["ann", "cat"] {
        asks(&mut writes, 167, login);
    }
    run(&mut world, &writes, &reads);
    run(&mut world, &writes, &reads);
    writes.checkpoint();
    world.picture("orders#167", pushed("bbbb002"));
    for login in ["ann", "cat", "dan"] {
        asks(&mut writes, 167, login);
    }
    run(&mut world, &writes, &reads);
    run(&mut world, &writes, &reads);
}

#[test]
fn asks_reviewer_excluding_gh_login_without_me_in_config() {
    let mut world = World::new("ask-no-me");
    std::fs::write(
        world.state_dir.config(),
        serde_json::json!({
            "repos": [{"repo": "acme/orders", "name": "orders"}],
            "notifications": false
        })
        .to_string(),
    )
    .unwrap();
    world.ticket_session("ORD-5");
    world.pr("orders#167", Pr::InReview, on_ticket("a000167", "ORD-5"));
    let mut reads = MockGitHost::new();
    reads.expect_merged_reviews().returning(|_, _| {
        Ok(vec![MergedReview {
            author: Some("carl".parse().unwrap()),
            reviewers: ["me", "ann"].map(|s| s.parse().unwrap()).to_vec(),
        }])
    });
    let mut account = MockGitHost::new();
    account
        .expect_login()
        .withf(|host| host == "github.com")
        .returning(|_| Ok("me".parse().unwrap()));
    let mut writes = MockGitHost::new();
    asks(&mut writes, 167, "ann");
    Ask::run(&mut world.ctx(NOW), &writes, &reads, Some(&account)).unwrap();
}

#[test]
fn a_group_asked_halfway_is_asked_in_full_at_the_next_check() {
    let mut world = World::new("ask-group-halfway");
    std::fs::write(
        world.state_dir.config(),
        serde_json::json!({
            "me": "me",
            "repos": [{"repo": "acme/orders", "name": "orders"}],
            "default_reviewer_group": "backend",
            "groups": {"backend": ["ann", "bob"]},
            "notifications": false
        })
        .to_string(),
    )
    .unwrap();
    world.ticket_session("ORD-5");
    world.pr("orders#167", Pr::InReview, on_ticket("a000167", "ORD-5"));
    let mut writes = MockGitHost::new();
    asks(&mut writes, 167, "ann");
    writes
        .expect_request_reviewers()
        .withf(|_, _, logins| logins == ["bob".parse().unwrap()])
        .times(1)
        .returning(|_, _, _| Wrote::Unreached(prw_core::githost::Why("no network".into())));
    run(&mut world, &writes, &MockGitHost::new());
    writes.checkpoint();

    let ann_asked = Picture {
        requested: vec!["ann".into()],
        ..on_ticket("a000167", "ORD-5")
    };
    world.picture("orders#167", ann_asked);
    let asked = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let seen = std::sync::Arc::clone(&asked);
    writes
        .expect_request_reviewers()
        .returning(move |_, _, logins| {
            seen.lock()
                .unwrap()
                .extend(logins.iter().map(ToString::to_string));
            Wrote::Done(String::new())
        });
    run(&mut world, &writes, &MockGitHost::new());
    assert!(
        asked.lock().unwrap().contains(&"bob".to_string()),
        "bob is never asked"
    );
}

#[test]
fn reviewers_are_asked_unless_a_person_other_than_me_already_reviewed() {
    let mut world = World::new("ask-person-reviewed");
    world.ticket_session("ORD-11");
    world.ticket_session("ORD-12");
    world.ticket_session("ORD-13");

    let by_person = Picture {
        reviews: vec![Review {
            by: "alice".into(),
            state: "COMMENTED".into(),
            mine: false,
            ..Review::default()
        }],
        ..on_ticket("a000011", "ORD-11")
    };
    let by_me = Picture {
        reviews: vec![Review {
            by: "me".into(),
            state: "COMMENTED".into(),
            mine: true,
            ..Review::default()
        }],
        ..on_ticket("a000012", "ORD-12")
    };
    let by_bot = Picture {
        reviews: vec![Review {
            by: "build-bot[bot]".into(),
            state: "COMMENTED".into(),
            mine: false,
            ..Review::default()
        }],
        ..on_ticket("a000013", "ORD-13")
    };
    world.pr("orders#11", Pr::InReview, by_person);
    world.pr("orders#12", Pr::InReview, by_me);
    world.pr("orders#13", Pr::InReview, by_bot);

    let (mut writes, reads) = (MockGitHost::new(), reviewed_merged_prs());
    asks(&mut writes, 12, "ann");
    asks(&mut writes, 13, "bob");
    run(&mut world, &writes, &reads);
}

#[test]
fn the_reviewer_lookup_gets_a_since_date_of_now_minus_days() {
    let mut world = World::new("ask-since-date");
    world.ticket_session("ORD-21");
    world.pr("orders#21", Pr::InReview, on_ticket("a000021", "ORD-21"));

    let expected = &clock::stamp(NOW - DAYS * clock::DAY)[..10];
    assert_eq!(expected, "2024-09-04");
    let mut reads = MockGitHost::new();
    reads
        .expect_merged_reviews()
        .withf(|_, since| since == "2024-09-04")
        .times(1)
        .returning(|_, _| {
            Ok(vec![MergedReview {
                author: "carl".parse().ok(),
                reviewers: vec!["alice".parse().unwrap()],
            }])
        });
    let mut writes = MockGitHost::new();
    asks(&mut writes, 21, "alice");
    run(&mut world, &writes, &reads);
}
