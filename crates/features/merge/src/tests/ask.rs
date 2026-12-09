use prw_core::account::MockAccount;
use prw_core::githost::MockGitHost;
use prw_core::githost::{MergedReview, Wrote};
use prw_core::prwrites::MockPrWrites;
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

fn asks(writes: &mut MockPrWrites, number: u64, login: &'static str) {
    writes
        .expect_request_reviewers()
        .withf(move |_, asked, logins| {
            *asked == prw_types::PrNumber::new(number) && logins == [login.parse().unwrap()]
        })
        .times(1)
        .returning(|_, _, _| Wrote::Done(String::new()));
}

fn run(world: &mut World, writes: &MockPrWrites, reads: &MockGitHost) {
    let mut account = MockAccount::new();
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
    let (mut writes, reads) = (MockPrWrites::new(), reviewed_merged_prs());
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
    let (mut writes, reads) = (MockPrWrites::new(), reviewed_merged_prs());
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
    let (mut writes, reads) = (MockPrWrites::new(), MockGitHost::new());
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
    let mut account = MockAccount::new();
    account
        .expect_login()
        .withf(|host| host == "github.com")
        .returning(|_| Ok("me".parse().unwrap()));
    let mut writes = MockPrWrites::new();
    asks(&mut writes, 167, "ann");
    Ask::run(&mut world.ctx(NOW), &writes, &reads, Some(&account)).unwrap();
}
