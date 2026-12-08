use prw_core::config::Settings;
use prw_core::githost::{Why, Wrote};
use prw_core::prwrites::MockPrWrites;
use prw_core::HostError;
use serde_json::{json, Value};

use super::*;
use crate::sessionworld::{World, KEY};

fn watched(w: &World) {
    Settings::put(
        &w.state_dir(),
        &["repos"],
        json!([{"repo": "acme/orders", "name": "orders"}]),
    )
    .unwrap();
}

fn offered(w: &mut World, head: &str) {
    watched(w);
    Claim::offer(&mut w.conn, KEY, Some(head)).unwrap();
}

fn press(w: &mut World, writes: Result<&dyn PrWrites, &str>, head: &str) -> (u16, Value) {
    w.ctx(|state_dir, _, _, ctx| {
        Approve::of(state_dir, writes)
            .press(ctx, &json!({"repo": "orders", "pr": 301, "head": head}))
    })
}

#[test]
fn a_pressed_approval_is_posted_once_at_the_offered_head_and_the_offer_goes() {
    let mut w = World::new("approve-once");
    offered(&mut w, "a000301");
    let mut writes = MockPrWrites::new();
    writes
        .expect_approve()
        .withf(|repo, number, head| {
            repo.repo.as_str() == "acme/orders"
                && *number == prw_types::PrNumber::new(301)
                && head.as_str() == "a000301"
        })
        .times(1)
        .returning(|_, _, _| Wrote::Done("r1".into()));
    let (code, said) = press(&mut w, Ok(&writes), "a000301");
    assert_eq!(code, 200, "{said}");
    assert_eq!(said["message"], "Approved orders#301 at a000301");
    assert_eq!(Claim::offered(&w.conn, KEY).unwrap(), None);
    let (again, _) = press(&mut w, Ok(&writes), "a000301");
    assert_eq!(again, 409);
}

#[test]
fn a_head_other_than_the_offered_one_is_refused_and_nothing_is_posted() {
    let mut w = World::new("approve-moved");
    offered(&mut w, "a000301");
    let writes = MockPrWrites::new();
    let (code, said) = press(&mut w, Ok(&writes), "a000999");
    assert_eq!(code, 409);
    assert_eq!(
        said["message"],
        "orders#301 was offered for approval at a000301, not a000999: it changed"
    );
}

#[test]
fn an_approval_github_refuses_keeps_the_offer_and_says_why() {
    let mut w = World::new("approve-refused");
    offered(&mut w, "a000301");
    let mut writes = MockPrWrites::new();
    writes
        .expect_approve()
        .times(1)
        .returning(|_, _, _| Wrote::Refused(Why("HTTP 422: not allowed".into())));
    let (code, said) = press(&mut w, Ok(&writes), "a000301");
    assert_eq!(code, 502);
    assert!(
        said["message"]
            .as_str()
            .unwrap()
            .starts_with("GitHub did not take the approval: "),
        "{said}"
    );
    assert_eq!(
        Claim::offered(&w.conn, KEY).unwrap().as_deref(),
        Some("a000301")
    );
}

#[test]
fn with_no_gh_the_press_says_its_line_and_keeps_the_offer() {
    let mut w = World::new("approve-no-gh");
    offered(&mut w, "a000301");
    let why = HostError::NoProgram.to_string();
    let (code, said) = press(&mut w, Err(&why), "a000301");
    assert_eq!(code, 502);
    assert_eq!(
        said["message"],
        "GitHub did not take the approval: gh is not installed: PR Watch reads GitHub through it"
    );
    assert_eq!(
        Claim::offered(&w.conn, KEY).unwrap().as_deref(),
        Some("a000301")
    );
}

#[test]
fn a_pr_prw_does_not_watch_is_refused() {
    let mut w = World::new("approve-unwatched");
    let writes = MockPrWrites::new();
    let (code, said) = press(&mut w, Ok(&writes), "a000301");
    assert_eq!(code, 400);
    assert_eq!(
        said["message"],
        "orders #301 is not a PR of a repo prw watches"
    );
}
