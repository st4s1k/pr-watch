use prw_pr::picture::{Picture, Say, Thread};
use prw_pr::pr::Pr;
use prw_pr::readers::Readers;
use prw_store::keep::SayEvent;

use crate::post::{Post, Sent};
use crate::pushworld::{picture, quiet_thread, World, KEY, NOW};

const SWITCH_OFF: &str = r#"{"me": "me", "notifications": false, "post_every_reply": {"on": false},
    "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;

fn ann_asked() -> Picture {
    Picture {
        threads: vec![Thread {
            id: "t-1".into(),
            by: "ann".into(),
            at: "1970-01-12T00:00:00Z".into(),
            comments: vec![Say {
                by: "ann".into(),
                at: "1970-01-12T00:00:00Z".into(),
                id: 1,
                ..Say::default()
            }],
            ..Thread::default()
        }],
        ..picture("aaaa111")
    }
}

fn post(world: &mut World, word: &str, text: &str) -> i64 {
    world.keep_note("said", &format!("{KEY}/t-1"), word);
    world.reply(KEY, "t-1", text);
    let id = world.written(KEY)[0].id;
    world.move_reply(id, SayEvent::Due);
    let mut host = quiet_thread();
    host.expect_reply()
        .returning(|_, _, _, _| prw_core::githost::Wrote::Done(String::new()));
    let (repo, reply) = (world.repo(), world.due(KEY).remove(0));
    let sent = Post::of(&host).one(&mut world.ctx(NOW), &repo, KEY, &reply);
    assert!(matches!(sent, Sent::Posted));
    id
}

fn unread(world: &World) -> String {
    let mut picture = Picture::kept(&world.conn, KEY).unwrap();
    picture.settle_closed(&world.conn);
    picture.threads[0].unread.clone()
}

fn world(name: &str) -> World {
    let mut world = World::new(name);
    world.pr(KEY, Pr::InReview, ann_asked());
    world
}

#[test]
fn a_posted_not_changed_reply_keeps_a_hold_with_its_post_for_the_teammate_to_read_it() {
    let mut world = world("hold-kept");
    let id = post(&mut world, "not changed: it stays", "It stays.");
    assert_eq!(
        world.note(Readers::WAITS, "orders#167/t-1"),
        Some(id.to_string())
    );
    assert_eq!(unread(&world), "ann");
}

#[test]
fn a_fixed_reply_holds_nothing() {
    let mut world = world("hold-fixed");
    post(&mut world, "fixed: renamed", "Renamed.");
    assert_eq!(world.note(Readers::WAITS, "orders#167/t-1"), None);
    assert_eq!(unread(&world), "");
}

#[test]
fn a_reply_posted_with_the_switch_off_holds_nothing_even_when_it_is_on_again() {
    let mut world = world("hold-off");
    let switched_on = std::fs::read(world.state_dir.config()).unwrap();
    std::fs::write(world.state_dir.config(), SWITCH_OFF).unwrap();
    post(&mut world, "not changed: it stays", "It stays.");
    std::fs::write(world.state_dir.config(), switched_on).unwrap();
    assert_eq!(world.note(Readers::WAITS, "orders#167/t-1"), None);
    assert_eq!(unread(&world), "");
}

#[test]
fn a_reply_posted_with_the_switch_on_still_holds_once_it_is_off() {
    let mut world = world("hold-on-then-off");
    post(&mut world, "not changed: it stays", "It stays.");
    std::fs::write(world.state_dir.config(), SWITCH_OFF).unwrap();
    assert_eq!(unread(&world), "ann");
}

#[test]
fn a_second_not_changed_in_the_thread_holds_nothing_until_it_is_posted_too() {
    let mut world = world("hold-second");
    post(&mut world, "not changed: it stays", "It stays.");
    world.keep_note("said", "orders#167/t-1", "not changed: still");
    world.reply(KEY, "t-1", "Still the same.");
    assert_eq!(unread(&world), "");
}

#[test]
fn a_thread_marked_on_the_card_holds_nothing() {
    let mut world = world("hold-marked");
    post(&mut world, "not changed: it stays", "It stays.");
    world.keep_note("mark", "orders#167/t-1", "left as is");
    assert_eq!(unread(&world), "");
}

#[test]
fn a_comment_by_a_bot_and_one_by_nobody_hold_nothing() {
    for (login, bot) in [
        ("ci-helper[bot]", false),
        ("", false),
        ("ghost", false),
        ("ci", true),
    ] {
        let mut world = World::new("hold-bot");
        let mut asked = ann_asked();
        asked.threads[0].by = login.into();
        asked.threads[0].bot = bot;
        asked.threads[0].comments[0].by = login.into();
        world.pr(KEY, Pr::InReview, asked);
        post(&mut world, "not changed: it stays", "It stays.");
        assert_eq!(unread(&world), "", "{login}");
    }
}
