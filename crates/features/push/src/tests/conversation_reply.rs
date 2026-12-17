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
    let mut reads = MockGitHost::new();
    reads.expect_talk().returning(move |_, _| Ok(talk(bob)));
    let mut writes = MockGitHost::new();
    writes
        .expect_comment()
        .returning(|_, _, _| Wrote::Done(String::new()));
    let repo = world.repo();

    for later in [0, 3600, 48 * 3600] {
        Post::of(&writes, &reads).due(&mut world.ctx(NOW + later), &repo, KEY);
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
