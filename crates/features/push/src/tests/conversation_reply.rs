use prw_core::githost::remotepr::Talk;
use prw_core::githost::{MockGitHost, Wrote};
use prw_pr::picture::{Picture, Thread};
use prw_pr::pr::Pr;
use prw_store::keep::{self, Say, SayEvent};
use serde_json::json;

use crate::post::Post;
use crate::pushworld::{picture, World, KEY, NOW};

const BEFORE: &str = "1970-01-10T00:00:00Z";
const AFTER: &str = "1970-01-20T00:00:00Z";

fn comment(id: &str, by: &str, at: &str, body: &str) -> serde_json::Value {
    json!({"id": id, "url": format!("https://github.com/acme/orders/pull/167#{id}"),
        "createdAt": at, "body": body, "isMinimized": false,
        "author": {"login": by, "__typename": "User", "name": null}})
}

fn talk(bob: bool) -> Talk {
    let mut nodes = vec![comment("c-ann", "ann", BEFORE, "Please rename the helper.")];
    if bob {
        nodes.push(comment("c-bob", "bob", AFTER, "Which release is this for?"));
    }
    Talk::read(&json!({
        "comments": {"totalCount": nodes.len(), "nodes": nodes},
        "reviews": {"totalCount": 0, "nodes": []}
    }))
    .unwrap()
}

fn say(id: &str, by: &str) -> Thread {
    Thread {
        id: id.into(),
        by: by.into(),
        kind: "conversation".into(),
        ..Thread::default()
    }
}

fn host(
    bob: bool,
    times: Option<usize>,
    reply: impl Fn() -> Wrote + Send + Sync + 'static,
) -> MockGitHost {
    let mut host = MockGitHost::new();
    host.expect_talk().returning(move |_, _| Ok(talk(bob)));
    let exp = host.expect_comment();
    if let Some(n) = times {
        exp.times(n);
    }
    exp.returning(move |_, _, _| reply());
    host
}

fn after_three_checks(name: &str, bob: bool) -> Option<Say> {
    let mut world = World::new(name);
    world.pr(
        KEY,
        Pr::InReview,
        Picture {
            threads: vec![say("c-ann", "ann"), say("c-bob", "bob")],
            ..picture("aaaa111")
        },
    );
    world.reply(KEY, "c-ann", "Renamed.");
    let id = world.written(KEY)[0].id;
    world.move_reply(id, SayEvent::Due);
    let host = host(bob, None, || Wrote::Done(String::new()));
    let repo = world.repo();

    for later in [0, 3600, 48 * 3600] {
        Post::of(&host).due(&mut world.ctx(NOW + later), &repo, KEY);
    }

    keep::Replies::on(&world.conn).state(id).unwrap()
}

#[test]
fn control_an_answer_to_the_only_conversation_comment_is_posted() {
    assert_eq!(after_three_checks("conv-one", false), Some(Say::Posted));
}

#[test]
fn an_answer_to_one_conversation_comment_is_posted_though_a_colleague_asked_something_else_later() {
    assert_eq!(after_three_checks("conv-two", true), Some(Say::Posted));
}

#[test]
fn a_reply_during_a_github_pause_stays_due_and_posts_once_after_the_pause() {
    let mut world = World::new("pause-reply");
    world.pr(
        KEY,
        Pr::InReview,
        Picture {
            threads: vec![say("c-ann", "ann")],
            ..picture("aaaa111")
        },
    );
    world.reply(KEY, "c-ann", "Renamed.");
    let id = world.written(KEY)[0].id;
    world.move_reply(id, SayEvent::Due);
    let repo = world.repo();

    let paused = host(false, Some(1), || {
        Wrote::Unreached(prw_core::githost::Why(
            "GitHub asks for a pause until 2026-12-17T14:41:00Z".into(),
        ))
    });
    assert_eq!(Post::of(&paused).due(&mut world.ctx(NOW), &repo, KEY), 0);
    assert_eq!(
        keep::Replies::on(&world.conn).state(id).unwrap(),
        Some(Say::Due)
    );

    let resumed = host(false, Some(1), || Wrote::Done(String::new()));
    assert_eq!(
        Post::of(&resumed).due(&mut world.ctx(NOW + 1200), &repo, KEY),
        1
    );
    assert_eq!(
        keep::Replies::on(&world.conn).state(id).unwrap(),
        Some(Say::Posted)
    );
}
