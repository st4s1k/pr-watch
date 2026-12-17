use prw_core::githost::{MockGitHost, ThreadTalk};
use prw_types::PrNumber;

use crate::pushworld::{World, KEY, NOW};

use super::*;

fn talk_reads(said: Vec<(String, i64)>) -> MockGitHost {
    let mut reads = MockGitHost::new();
    reads.expect_thread_talk().returning(move |_, _| {
        Ok(Some(ThreadTalk {
            said: said.clone(),
            ..ThreadTalk::default()
        }))
    });
    reads
}

fn repo(world: &World) -> Repo {
    let mut repo = world.repo();
    repo.me = "me".parse().ok();
    repo
}

#[test]
fn a_drafted_reply_is_dropped_when_my_own_later_comment_is_on_the_thread() {
    let world = World::new("reread-drop-mine");
    world.reply(KEY, "t-1", "Fixed.");
    let reply = world.written(KEY).pop().unwrap();
    let reads = talk_reads(vec![("me".into(), NOW + 10), ("alice".into(), NOW + 20)]);

    let result = refusal(&reads, &repo(&world), PrNumber::new(167), &reply, None).unwrap();
    assert!(matches!(result, Some(Refusal::Drop(_))));
}

#[test]
fn a_drafted_reply_is_held_when_a_colleague_commented_after_the_draft() {
    let world = World::new("reread-hold-colleague");
    world.reply(KEY, "t-1", "Fixed.");
    let reply = world.written(KEY).pop().unwrap();
    let reads = talk_reads(vec![("alice".into(), NOW + 10)]);

    let result = refusal(&reads, &repo(&world), PrNumber::new(167), &reply, None).unwrap();
    assert!(matches!(result, Some(Refusal::Hold(_))));
}

#[test]
fn a_drafted_reply_is_posted_when_only_older_comments_exist() {
    let world = World::new("reread-post-older");
    world.reply(KEY, "t-1", "Fixed.");
    let reply = world.written(KEY).pop().unwrap();
    let reads = talk_reads(vec![("me".into(), NOW - 20), ("alice".into(), NOW - 10)]);

    let result = refusal(&reads, &repo(&world), PrNumber::new(167), &reply, None).unwrap();
    assert!(result.is_none());
}
