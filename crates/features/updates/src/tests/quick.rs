use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use prw_core::releasefeed::MockReleaseFeed;
use prw_core::HostError;
use serde_json::json;

use super::{Asked, Quick, LAST};
use crate::look::Look;
use crate::saved::Saved;
use crate::world::World;

fn asked(answer: Result<(Option<String>, String), HostError>) -> Asked {
    let mut feed = MockReleaseFeed::new();
    let mut answer = Some(answer);
    feed.expect_list_since()
        .withf(|_, _, etag| etag.as_deref() == Some("v1"))
        .returning(move |_, _, _| answer.take().expect("asked once"));
    Asked::of(Some(&feed), "github.com", "acme/pr-watch", Some("v1"))
}

#[test]
fn an_unchanged_or_not_modified_etag_is_unchanged_a_new_one_changed_and_no_gh_unknown() {
    let listed = |etag: &str| Ok((Some(etag.to_string()), "[]".to_string()));
    assert!(matches!(asked(listed("v1")), Asked::Unchanged));
    assert!(matches!(
        asked(Err(HostError::NotModified("304".into()))),
        Asked::Unchanged
    ));
    assert!(matches!(asked(listed("v2")), Asked::Changed(etag) if etag == "v2"));
    assert!(matches!(
        Asked::of(None, "github.com", "acme/pr-watch", Some("v1")),
        Asked::Unknown
    ));
}

#[test]
fn the_quick_look_after_a_full_look_sends_the_kept_mark_and_runs_no_second_full_look() {
    const MARK: &str = "W/\"abc\"";
    let mut world = World::new("quick-after-full");
    let here = world.app("github.com/acme/pr-watch");
    let full_looks = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&full_looks);
    world.feed.expect_list().returning(move |_, _| {
        counted.fetch_add(1, Ordering::SeqCst);
        Ok("[]".into())
    });
    let sent = Arc::new(std::sync::Mutex::new(Vec::new()));
    let heard = Arc::clone(&sent);
    world
        .feed
        .expect_list_since()
        .returning(move |_, _, etag: Option<String>| {
            heard.lock().expect("a list").push(etag.clone());
            if etag.as_deref() == Some(MARK) {
                Err(HostError::NotModified("304".into()))
            } else {
                Ok((Some(MARK.into()), "[]".into()))
            }
        });
    Saved(&world.state_dir).remember(json!({ "etag": MARK }));
    *LAST.lock().expect("the quick clock") = None;

    Look::of(&world.state_dir, &here, None, Some(&world.feed)).check(false);
    let ran = Quick {
        state_dir: &world.state_dir,
        here: &here,
        git: None,
        feed: Some(&world.feed),
    }
    .run(21_600);

    assert_eq!(
        (
            sent.lock().expect("a list").clone(),
            full_looks.load(Ordering::SeqCst),
            ran
        ),
        (vec![Some(MARK.to_string())], 1, false)
    );
}

#[test]
fn a_quick_look_whose_full_look_could_not_read_the_release_list_keeps_no_mark() {
    let mut world = World::new("quick-no-list");
    let here = world.checkout();
    world
        .feed
        .expect_list_since()
        .returning(|_, _, _| Ok((Some("W/\"abc\"".into()), "[]".into())));
    world.one_release_behind(&[]);
    *LAST.lock().expect("the quick clock") = None;

    let ran = Quick {
        state_dir: &world.state_dir,
        here: &here,
        git: Some(&world.git),
        feed: Some(&world.feed),
    }
    .run(21_600);

    assert!(ran);
    let saved = Saved(&world.state_dir).read();
    assert!(saved["error"].is_null(), "{saved}");
    assert!(saved["etag"].is_null(), "{saved}");
}
