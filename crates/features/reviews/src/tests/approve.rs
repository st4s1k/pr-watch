use prw_core::config::Settings;
use prw_core::githost::MockGitHost;
use prw_core::githost::{Why, Wrote};
use serde_json::{json, Value};

use super::*;
use crate::sessionworld::{World, KEY};

fn offered(w: &mut World, head: &str) {
    Settings::put(
        &w.state_dir(),
        &["repos"],
        json!([{"repo": "acme/orders", "name": "orders"}]),
    )
    .unwrap();
    Claim::offer(&mut w.conn, KEY, Some(head)).unwrap();
}

fn press(w: &mut World, writes: Result<&dyn GitHost, &str>, head: &str) -> (u16, Value) {
    w.ctx(|state_dir, _, _, ctx| {
        Approve::of(state_dir, writes)
            .press(ctx, &json!({"repo": "orders", "pr": 301, "head": head}))
    })
}

#[test]
fn approve_shell_posts_once_guards_head_and_keeps_offer_on_refusal() {
    let mut w = World::new("approve-shell");
    let mut writes = MockGitHost::new();
    let (unwatched_code, _) = press(&mut w, Ok(&writes), "a000301");
    assert_eq!(unwatched_code, 400);

    offered(&mut w, "a000301");
    assert_eq!(press(&mut w, Ok(&writes), "a000999").0, 409);

    let mut seq = mockall::Sequence::new();
    writes
        .expect_approve()
        .times(1)
        .in_sequence(&mut seq)
        .returning(|_, _, _| Wrote::Refused(Why("HTTP 422".into())));
    writes
        .expect_approve()
        .withf(|repo, number, head| {
            repo.repo.as_str() == "acme/orders"
                && *number == prw_types::PrNumber::new(301)
                && head.as_str() == "a000301"
        })
        .times(1)
        .in_sequence(&mut seq)
        .returning(|_, _, _| Wrote::Done("r1".into()));

    assert_eq!(press(&mut w, Ok(&writes), "a000301").0, 502);
    assert_eq!(
        Claim::offered(&w.conn, KEY).unwrap().as_deref(),
        Some("a000301")
    );
    let (code, said) = press(&mut w, Ok(&writes), "a000301");
    assert_eq!(code, 200, "{said}");
    assert_eq!(Claim::offered(&w.conn, KEY).unwrap(), None);
    assert_eq!(press(&mut w, Ok(&writes), "a000301").0, 409);
}
