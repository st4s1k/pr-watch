use prw_core::githost::{MergedReview, MockGitHost, Why, Wrote};
use prw_core::HostError;
use prw_pr::picture::{AskEvent, Picture, Review};
use prw_pr::pr::Pr;

use crate::world::World;

use super::*;

use std::sync::{Arc, Mutex};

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

fn to_ask_the_team(name: &str) -> World {
    let world = to_ask(name);
    the_group_is(&world, "team", &["ann", "bob", "cat"]);
    world
}

fn the_group_is(world: &World, name: &str, logins: &[&str]) {
    let config = serde_json::json!({
        "me": "me",
        "repos": [{"repo": "acme/orders", "name": "orders"}],
        "groups": {name: logins},
        "default_reviewer_group": name,
        "tickets": {"ask_reviewers": true},
        "ask_again": {"on": true},
    });
    std::fs::write(world.state_dir.config(), config.to_string()).unwrap();
}

fn github_lists(world: &mut World, requested: &[&str], draft: bool) {
    let mut picture = listing(requested);
    picture.flags.draft = draft;
    world.picture(KEY, picture);
}

fn listing(requested: &[&str]) -> Picture {
    Picture {
        head: "a000167".parse().ok(),
        ticket: "ORD-5".parse().ok(),
        requested: requested.iter().map(ToString::to_string).collect(),
        ..Picture::default()
    }
}

fn approved_by(login: &str) -> Vec<Review> {
    vec![Review {
        by: login.into(),
        state: "APPROVED".into(),
        by_a_person: true,
        ..Review::default()
    }]
}

fn note_of_an_older_version(world: &World, asked: &str) {
    keep::Keep::on(&world.conn)
        .note_put(GROUP_ASKED, KEY, asked)
        .unwrap();
}

fn warnings(world: &World) -> usize {
    prw_errors::Record::list(&world.conn, true)
        .unwrap()
        .iter()
        .filter(|record| !record.resolved())
        .count()
}

fn marked(world: &World) -> Option<String> {
    Asked::get(&world.conn, KEY).unwrap()
}

fn asked_at_a_check(
    world: &mut World,
    answer: impl Fn(&str) -> Wrote + Send + 'static,
) -> Vec<String> {
    let asked = Arc::new(Mutex::new(Vec::new()));
    let calls = Arc::clone(&asked);
    let mut host = host_with(|| Ok(vec![]));
    host.expect_request_reviewers()
        .returning(move |_, _, logins| {
            let login = logins[0].to_string();
            let wrote = answer(&login);
            calls.lock().unwrap().push(login);
            wrote
        });
    Ask::run(&mut world.ctx(NOW), &host, |_| true).unwrap();
    let asked = asked.lock().unwrap().clone();
    asked
}

fn done(_: &str) -> Wrote {
    Wrote::Done(String::new())
}

fn unreached_at_bob(login: &str) -> Wrote {
    match login {
        "bob" => Wrote::Unreached(Why("no network".into())),
        _ => done(login),
    }
}

fn group_note(world: &World) -> Option<String> {
    keep::Keep::on(&world.conn)
        .note_get(GROUP_ASKED, KEY)
        .unwrap()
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

fn start_note(world: &World) -> Option<String> {
    keep::Keep::on(&world.conn)
        .note_get(GROUP_START, KEY)
        .unwrap()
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
    Ask::run(&mut world.ctx(NOW), &host, |_| true).unwrap();
    Ask::run(&mut world.ctx(NOW), &host, |_| true).unwrap();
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
    Ask::run(&mut world.ctx(NOW), &garbled, |_| true).unwrap();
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
    Ask::run(&mut world.ctx(NOW), &good, |_| true).unwrap();
    assert_eq!(
        Asked::get(&world.conn, KEY).unwrap().as_deref(),
        Some("ann")
    );
}

#[test]
fn a_repo_with_no_past_reviews_is_marked_as_asked_nobody() {
    let mut world = to_ask("ask-nobody");
    let host = host_with(|| Ok(vec![]));
    Ask::run(&mut world.ctx(NOW), &host, |_| true).unwrap();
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

    let (done, said) = log::captured(|| Ask::run(&mut world.ctx(NOW), &host, |_| true));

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

    let (done, said) = log::captured(|| Ask::run(&mut world.ctx(NOW), &host, |_| true));

    assert!(done.is_ok(), "{done:?}");
    assert!(said[1].starts_with(&format!("{unread}: ")), "{said:?}");
    assert_eq!(Asked::get(&world.conn, unread).unwrap(), None);
    assert!(Asked::get(&world.conn, KEY).unwrap().is_some());
}

#[test]
fn the_rest_of_a_group_is_asked_at_the_check_after_one_github_did_not_answer() {
    let mut world = to_ask_the_team("ask-group-rest");
    assert_eq!(
        asked_at_a_check(&mut world, unreached_at_bob),
        ["ann", "bob"]
    );
    assert_eq!(Asked::get(&world.conn, KEY).unwrap(), None);

    github_lists(&mut world, &["ann"], false);
    assert_eq!(asked_at_a_check(&mut world, done), ["bob", "cat"]);
    assert_eq!(
        Asked::get(&world.conn, KEY).unwrap().as_deref(),
        Some("team")
    );
    assert_eq!(group_note(&world), None);

    assert_eq!(asked_at_a_check(&mut world, done), Vec::<String>::new());
}

#[test]
fn a_first_member_whose_answer_got_lost_is_not_asked_twice_and_the_rest_are_asked() {
    let mut world = to_ask_the_team("ask-group-lost");
    let lost = |_: &str| Wrote::Unsure(Why("the answer got lost".into()));
    assert_eq!(asked_at_a_check(&mut world, lost), ["ann"]);

    github_lists(&mut world, &["ann"], false);
    assert_eq!(asked_at_a_check(&mut world, done), ["bob", "cat"]);
}

#[test]
fn a_member_you_asked_by_hand_between_two_checks_is_not_asked_again() {
    let mut world = to_ask_the_team("ask-group-by-hand");
    asked_at_a_check(&mut world, unreached_at_bob);

    github_lists(&mut world, &["ann", "cat"], false);
    assert_eq!(asked_at_a_check(&mut world, done), ["bob"]);
}

#[test]
fn a_pr_set_to_draft_between_two_checks_asks_nobody_of_its_group() {
    let mut world = to_ask_the_team("ask-group-draft");
    asked_at_a_check(&mut world, unreached_at_bob);

    github_lists(&mut world, &["ann"], true);
    assert_eq!(asked_at_a_check(&mut world, done), Vec::<String>::new());
    assert_eq!(group_note(&world).as_deref(), Some("ann"));
}

#[test]
fn a_group_is_not_asked_when_github_asked_somebody_before_the_first_look() {
    let mut world = to_ask_the_team("ask-group-seen");
    github_lists(&mut world, &["dan"], false);
    assert_eq!(asked_at_a_check(&mut world, done), Vec::<String>::new());
    assert_eq!(
        Asked::get(&world.conn, KEY).unwrap().as_deref(),
        Some("seen")
    );
}

#[test]
fn a_member_who_already_reviewed_is_not_asked_again() {
    let mut world = to_ask_the_team("ask-group-reviewed");
    note_of_an_older_version(&world, "ann");
    let picture = Picture {
        reviews: approved_by("Bob"),
        ..listing(&["ann"])
    };
    world.picture(KEY, picture);

    assert_eq!(asked_at_a_check(&mut world, done), ["cat"]);
}

#[test]
fn a_member_you_took_off_is_not_asked_again() {
    let mut world = to_ask_the_team("ask-group-taken-off");
    note_of_an_older_version(&world, "ann");
    let picture = Picture {
        asks: vec![AskEvent {
            login: "Bob".into(),
            removed: true,
            ..AskEvent::default()
        }],
        ..listing(&["ann"])
    };
    world.picture(KEY, picture);

    assert_eq!(asked_at_a_check(&mut world, done), ["cat"]);
}

#[test]
fn a_past_reviewer_you_took_off_is_not_asked_in_turn() {
    let mut world = to_ask("ask-turn-taken-off");
    let picture = Picture {
        asks: vec![AskEvent {
            login: "Ann".into(),
            removed: true,
            ..AskEvent::default()
        }],
        ..listing(&[])
    };
    world.picture(KEY, picture);
    let mut host = host_with(|| {
        Ok(vec![MergedReview {
            author: "carl".parse().ok(),
            reviewers: ["ann", "bob"].map(|s| s.parse().unwrap()).to_vec(),
        }])
    });
    host.expect_request_reviewers()
        .times(1)
        .returning(|_, _, _| Wrote::Done(String::new()));

    Ask::run(&mut world.ctx(NOW), &host, |_| true).unwrap();
    assert_eq!(marked(&world).as_deref(), Some("bob"));
}

#[test]
fn a_group_taken_out_of_settings_halfway_asks_nobody_more() {
    let mut world = to_ask("ask-group-removed");
    note_of_an_older_version(&world, "ann");
    let picture = Picture {
        reviews: approved_by("ann"),
        ..listing(&[])
    };
    world.picture(KEY, picture);
    let mut host = host_with(|| {
        Ok(vec![MergedReview {
            author: "carl".parse().ok(),
            reviewers: vec!["zoe".parse().unwrap()],
        }])
    });
    host.expect_request_reviewers().times(0);

    Ask::run(&mut world.ctx(NOW), &host, |_| true).unwrap();
    assert_eq!(marked(&world).as_deref(), Some("seen"));
    assert_eq!(group_note(&world), None);
}

#[test]
fn another_group_set_halfway_is_not_asked() {
    let mut world = to_ask_the_team("ask-group-changed");
    asked_at_a_check(&mut world, unreached_at_bob);
    the_group_is(&world, "others", &["dan", "eve"]);
    github_lists(&mut world, &["ann"], false);

    assert_eq!(asked_at_a_check(&mut world, done), Vec::<String>::new());
    assert_eq!(marked(&world).as_deref(), Some("seen"));
    assert_eq!(group_note(&world), None);
    assert_eq!(start_note(&world), None);
}

#[test]
fn a_member_added_to_the_group_halfway_is_not_asked_and_the_rest_are() {
    let mut world = to_ask_the_team("ask-group-edited");
    asked_at_a_check(&mut world, unreached_at_bob);
    the_group_is(&world, "team", &["ann", "bob", "dan"]);
    github_lists(&mut world, &["ann"], false);

    assert_eq!(asked_at_a_check(&mut world, done), ["bob"]);
}

#[test]
fn another_group_set_before_anybody_was_reached_is_asked() {
    let mut world = to_ask_the_team("ask-group-nobody-yet");
    let unreached = |_: &str| Wrote::Unreached(Why("no network".into()));
    assert_eq!(asked_at_a_check(&mut world, unreached), ["ann"]);
    the_group_is(&world, "others", &["dan", "eve"]);

    assert_eq!(asked_at_a_check(&mut world, done), ["dan", "eve"]);
    assert_eq!(marked(&world).as_deref(), Some("others"));
}

#[test]
fn somebody_outside_the_group_you_asked_before_any_member_was_reached_stays_the_only_one() {
    let mut world = to_ask_the_team("ask-group-outsider");
    let unreached = |_: &str| Wrote::Unreached(Why("no network".into()));
    assert_eq!(asked_at_a_check(&mut world, unreached), ["ann"]);
    assert_eq!(warnings(&world), 1);
    github_lists(&mut world, &["dan"], false);

    assert_eq!(asked_at_a_check(&mut world, done), Vec::<String>::new());
    assert_eq!(marked(&world).as_deref(), Some("seen"));
    assert_eq!(warnings(&world), 0);
}

#[test]
fn a_damaged_note_of_the_groups_start_asks_nobody_and_says_so() {
    let mut world = to_ask_the_team("ask-group-damaged");
    asked_at_a_check(&mut world, unreached_at_bob);
    keep::Keep::on(&world.conn)
        .note_put(GROUP_START, KEY, "{")
        .unwrap();

    let (asked, said) = log::captured(|| asked_at_a_check(&mut world, done));

    assert_eq!(asked, Vec::<String>::new());
    assert!(said[0].starts_with(&format!("{KEY}: ")), "{said:?}");
    assert_eq!(marked(&world), None);
}
