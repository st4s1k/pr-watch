use prw_core::config::Settings;
use prw_core::githost::{ThreadTalk, Wrote};
use prw_core::table::Who;
use prw_pr::pr::Pr;
use prw_store::keep::{self, SayEvent, SayMove};
use prw_types::prkey::PrKey;
use serde_json::json;

use crate::settled::{Close, Outcome, Place};
use crate::world::{commented, Mocks, World, KEY, NOW};

use super::*;

const AT_15_08: i64 = 20_000 * 86_400 + 15 * 3600 + 8 * 60;

fn commented_world(name: &str) -> World {
    World::holding(name, Pr::Fixing, commented())
}

fn not_changed(world: &mut World, mocks: &Mocks) -> String {
    let state_dir = world.state_dir.clone();
    let pr: PrKey = KEY.parse().unwrap();
    let close = Close {
        outcome: Outcome::NoChange,
        why: "outside the ticket",
        reply: Some("Not in this PR."),
        message: None,
        place: Place::Folder(None),
        git: &mocks.git,
        words_missing: false,
    };
    close
        .settle(&mut world.ctx(NOW), &state_dir, &pr, "t-1")
        .unwrap()
}

fn posted_replies(world: &mut World, mocks: &Mocks, now: i64) -> String {
    let state_dir = world.state_dir.clone();
    let pr: PrKey = KEY.parse().unwrap();
    let post = Post::of(&mocks.host);
    Report::post_replies(&mut world.ctx(now), &state_dir, &pr, post).unwrap()
}

fn posting_nothing() -> Mocks {
    let mut mocks = Mocks::default();
    mocks.host.expect_reply().never();
    mocks
}

#[test]
fn post_replies_says_a_reply_is_posted_already_and_not_zero_of_zero() {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let mut world = commented_world("posted");
    let ctx = world.ctx(NOW);
    let replies = keep::Replies::on(ctx.conn);
    replies.put(ctx.reg, KEY, "t-1", "Fixed.", NOW).unwrap();
    let due = SayMove {
        event: SayEvent::Due,
        who: Who::App,
        why: "set up",
    };
    for reply in replies.written(KEY).unwrap() {
        replies.move_to(ctx.reg, reply.id, &due, NOW).unwrap();
    }
    let mut mocks = Mocks::default();
    mocks
        .host
        .expect_thread_talk()
        .returning(|_, _| Ok(Some(ThreadTalk::default())));
    mocks
        .host
        .expect_reply()
        .withf(|_, number, thread, body| {
            *number == prw_types::PrNumber::new(167)
                && thread == "t-1"
                && body.ends_with("-->\nFixed.")
        })
        .times(1)
        .returning(|_, _, _, _| Wrote::Done(String::new()));

    let first = posted_replies(&mut world, &mocks, AT_15_08);
    assert_eq!(first, "orders#167: 1 of 1 due replies posted\n");
    let again = posted_replies(&mut world, &mocks, AT_15_08 + 60);
    assert_eq!(
        again,
        "orders#167: 1 reply was posted at 15:08, none is due\n"
    );
}

#[test]
fn a_not_changed_reply_with_no_push_due_says_it_posts_at_the_next_check() {
    let mut world = commented_world("next-check");
    let mocks = posting_nothing();
    assert_eq!(
        not_changed(&mut world, &mocks),
        "orders#167: t-1 not changed, its reply posts at the next check\n"
    );
    assert_eq!(
        posted_replies(&mut world, &mocks, NOW),
        "orders#167: none is due, 1 posts at the next check\n"
    );
}

#[test]
fn a_not_changed_reply_with_a_fix_staged_still_says_it_waits_for_the_push() {
    let mut world = commented_world("staged");
    let staged = keep::Staged {
        folder: world.folder.display().to_string(),
        head: "aaaa111".parse().ok(),
        read: "aaaa111".parse().ok(),
    };
    keep::Keep::on(&world.conn)
        .put_staged(KEY, &staged, NOW)
        .unwrap();
    let mocks = posting_nothing();
    assert_eq!(
        not_changed(&mut world, &mocks),
        "orders#167: t-1 not changed, its reply is posted after the push\n"
    );
    assert_eq!(
        posted_replies(&mut world, &mocks, NOW),
        "orders#167: none is due, 1 wait for a push\n"
    );
}

#[test]
fn with_post_every_reply_off_the_not_changed_reply_words_keep_naming_the_push() {
    let mut world = commented_world("off");
    Settings::put(
        &world.state_dir,
        &["post_every_reply"],
        json!({"on": false}),
    )
    .unwrap();
    let mocks = posting_nothing();
    assert_eq!(
        not_changed(&mut world, &mocks),
        "orders#167: t-1 not changed, its reply is posted after the push\n"
    );
    assert_eq!(
        posted_replies(&mut world, &mocks, NOW),
        "orders#167: none is due, 1 wait for a push\n"
    );
}
