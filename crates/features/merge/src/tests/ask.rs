use prw_core::githost::{MergedReview, MockGitHost, Wrote};
use prw_core::HostError;
use prw_pr::picture::Picture;
use prw_pr::pr::Pr;

use crate::world::World;

use super::*;

const NOW: i64 = 20_000 * 86_400;
const KEY: &str = "orders#167";

fn to_ask(name: &str) -> World {
    let mut world = World::new(name);
    world.ticket_session("ORD-5");
    let pic = Picture {
        head: "a000167".parse().ok(),
        ticket: "ORD-5".parse().ok(),
        ..Picture::default()
    };
    world.pr(KEY, Pr::InReview, pic);
    world
}

fn host_with(
    merged_reviews: impl Fn() -> Result<Vec<MergedReview>, HostError> + Send + 'static,
) -> MockGitHost {
    let mut host = MockGitHost::new();
    host.expect_login().returning(|_| Ok("me".parse().unwrap()));
    host.expect_merged_reviews()
        .returning(move |_, _| merged_reviews());
    host
}

#[test]
fn ask_shell_rotates_and_requests_once_per_pr() {
    let mut world = to_ask("ask-shell");
    let mut host = host_with(|| {
        Ok(vec![MergedReview {
            author: "carl".parse().ok(),
            reviewers: ["bob", "ann", "ci[bot]", "me", "carl"]
                .map(|s| s.parse().unwrap())
                .to_vec(),
        }])
    });
    host.expect_request_reviewers()
        .withf(|_, asked, logins| {
            *asked == prw_types::PrNumber::new(167) && logins == ["ann".parse().unwrap()]
        })
        .times(1)
        .returning(|_, _, _| Wrote::Done(String::new()));
    Ask::run(&mut world.ctx(NOW), &host).unwrap();
    Ask::run(&mut world.ctx(NOW), &host).unwrap();
}

#[test]
fn a_failed_read_of_past_reviews_marks_nothing_and_the_next_check_asks() {
    let mut world = to_ask("ask-garbled");
    let garbled = host_with(|| {
        Err(HostError::Garbled {
            what: "GitHub's answer for orders is no JSON".into(),
            why: serde_json::from_str::<serde_json::Value>("<html>").unwrap_err(),
        })
    });
    Ask::run(&mut world.ctx(NOW), &garbled).unwrap();
    assert_eq!(Asked::get(&world.conn, KEY).unwrap(), None);

    let mut good = host_with(|| {
        Ok(vec![MergedReview {
            author: "carl".parse().ok(),
            reviewers: vec!["ann".parse().unwrap()],
        }])
    });
    good.expect_request_reviewers()
        .withf(|_, _, logins| logins == ["ann".parse().unwrap()])
        .times(1)
        .returning(|_, _, _| Wrote::Done(String::new()));
    Ask::run(&mut world.ctx(NOW), &good).unwrap();
    assert_eq!(
        Asked::get(&world.conn, KEY).unwrap().as_deref(),
        Some("ann")
    );
}

#[test]
fn a_repo_with_no_past_reviews_is_marked_as_asked_nobody() {
    let mut world = to_ask("ask-nobody");
    let host = host_with(|| Ok(vec![]));
    Ask::run(&mut world.ctx(NOW), &host).unwrap();
    assert_eq!(
        Asked::get(&world.conn, KEY).unwrap().as_deref(),
        Some("nobody")
    );
}

#[test]
fn a_pr_of_a_repo_no_longer_watched_is_not_read() {
    let mut world = to_ask("ask-unwatched");
    let unwatched = "billing#9";
    world.pr(unwatched, Pr::InReview, Picture::default());
    world.damage_picture(unwatched);
    let host = host_with(|| Ok(vec![]));

    let (done, said) = log::captured(|| Ask::run(&mut world.ctx(NOW), &host));

    assert!(done.is_ok(), "{done:?}");
    assert_eq!(said, Vec::<String>::new());
    assert!(Asked::get(&world.conn, KEY).unwrap().is_some());
}

#[test]
fn a_pr_that_cannot_be_read_stops_no_ask_for_another() {
    let mut world = to_ask("ask-unread");
    let unread = "orders#100";
    world.pr(unread, Pr::InReview, Picture::default());
    world.damage_picture(unread);
    let host = host_with(|| Ok(vec![]));

    let (done, said) = log::captured(|| Ask::run(&mut world.ctx(NOW), &host));

    assert!(done.is_ok(), "{done:?}");
    assert!(said[1].starts_with(&format!("{unread}: ")), "{said:?}");
    assert_eq!(Asked::get(&world.conn, unread).unwrap(), None);
    assert!(Asked::get(&world.conn, KEY).unwrap().is_some());
}
