use prw_core::config::Settings;
use prw_core::githost::MockGitHost;
use prw_core::githost::{Unread, Why, Wrote};
use prw_core::reach::Reach;
use serde_json::{json, Value};

use super::*;
use crate::sessionworld::{Mocks, World, KEY};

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

fn press_without_approving(w: &mut World) -> (u16, Value) {
    let mut mocks = Mocks::default();
    mocks.host.expect_approve().times(0);
    press(w, Ok(&mocks.host), "a000301")
}

#[test]
fn approve_is_not_sent_when_the_running_review_cannot_be_read() {
    let mut w = World::new("approve-lock-gone");
    offered(&mut w, "a000301");
    prw_store::testhelp::TestDb::rename_table(&w.state_dir().db(), "serve", "serve_gone").unwrap();

    let (code, said) = press_without_approving(&mut w);

    assert_eq!(code, 500, "{said}");
    assert_eq!(said["ok"], false, "{said}");
    let message = said["message"].as_str().unwrap_or_default();
    assert!(message.contains("could not read"), "{said}");
    assert!(message.contains(KEY), "{said}");
}

#[test]
fn approve_is_not_sent_when_your_change_request_cannot_be_read() {
    let mut w = World::new("approve-picture-gone");
    offered(&mut w, "a000301");
    prw_store::testhelp::TestDb::rename_table(&w.state_dir().db(), "pictures", "pictures_gone")
        .unwrap();

    let (code, said) = press_without_approving(&mut w);

    assert_eq!(code, 500, "{said}");
    assert_eq!(said["ok"], false, "{said}");
    let message = said["message"].as_str().unwrap_or_default();
    assert!(message.contains("could not read"), "{said}");
    assert!(message.contains(KEY), "{said}");
}

#[test]
fn an_approval_that_landed_is_never_sent_twice_when_the_state_breaks_after_it() {
    let mut w = World::new("approve-landed-unread");
    offered(&mut w, "a000301");
    let db = w.state_dir().db();
    let mut mocks = Mocks::default();
    mocks
        .host
        .expect_approve()
        .times(1)
        .returning(move |_, _, _| {
            prw_store::testhelp::TestDb::rename_table(&db, "serve", "serve_gone").unwrap();
            Wrote::Done("r1".into())
        });

    let (code, said) = press(&mut w, Ok(&mocks.host), "a000301");

    assert_eq!(code, 200, "{said}");
    assert_eq!(said["message"], "Approved orders#301 at a000301", "{said}");
    prw_store::testhelp::TestDb::rename_table(&w.state_dir().db(), "serve_gone", "serve").unwrap();
    assert_eq!(Claim::offered(&w.conn, KEY).unwrap(), None);
    let (again, said) = press(&mut w, Ok(&mocks.host), "a000301");
    assert_eq!(again, 409, "{said}");
}

fn asked(w: &mut World, head: &str) -> Asked {
    w.ctx(|state_dir, _, _, ctx| {
        Approve::of(state_dir, Err("no host"))
            .ask(ctx, &json!({"repo": "orders", "pr": 301, "head": head}))
            .unwrap()
    })
}

fn offered_at(w: &World) -> Option<String> {
    prw_store::keep::Keep::on(&w.conn)
        .note_get("review-offered-at", KEY)
        .unwrap()
}

#[test]
fn the_offer_is_spent_before_github_is_asked() {
    let mut w = World::new("approve-spent-first");
    offered(&mut w, "a000301");
    Claim::drop_approval(&mut w.conn, KEY, Some("a000301")).unwrap();
    let asked = asked(&mut w, "a000301");

    w.ctx(|_, _, _, ctx| Approve::take(ctx, &asked)).unwrap();

    assert_eq!(Claim::offered(&w.conn, KEY).unwrap(), None);
    assert_eq!(Claim::dropped(&w.conn, KEY).unwrap(), None);
    assert_eq!(offered_at(&w), None);
}

#[test]
fn an_offer_github_refused_comes_back_with_its_ready_time() {
    let mut w = World::new("approve-put-back");
    offered(&mut w, "a000301");
    prw_store::keep::Keep::on(&w.conn)
        .note_put("review-offered-at", KEY, "2026-01-01T00:00:00Z")
        .unwrap();
    let mut mocks = Mocks::default();
    mocks
        .host
        .expect_approve()
        .times(1)
        .returning(|_, _, _| Wrote::Refused(Why("HTTP 422".into())));

    let (code, said) = press(&mut w, Ok(&mocks.host), "a000301");

    assert_eq!(code, 502, "{said}");
    assert_eq!(
        said["message"],
        "GitHub did not take the approval: HTTP 422"
    );
    assert_eq!(
        Claim::offered(&w.conn, KEY).unwrap().as_deref(),
        Some("a000301")
    );
    assert_eq!(offered_at(&w).as_deref(), Some("2026-01-01T00:00:00Z"));
}

fn answered(world: &str, wrote: Wrote) -> (u16, String, Option<String>) {
    let mut w = World::new(world);
    offered(&mut w, "a000301");
    let mut mocks = Mocks::default();
    mocks
        .host
        .expect_approve()
        .times(1)
        .return_once(move |_, _, _| wrote);
    let (code, said) = press(&mut w, Ok(&mocks.host), "a000301");
    let message = said["message"].as_str().unwrap_or_default().to_string();
    (code, message, Claim::offered(&w.conn, KEY).unwrap())
}

#[test]
fn an_approval_with_no_answer_brings_the_offer_back_and_says_it_may_be_there() {
    let (code, message, offer) = answered("approve-unsure", Wrote::Unsure(Why("no answer".into())));

    assert_eq!(code, 502, "{message}");
    assert_eq!(offer.as_deref(), Some("a000301"));
    assert_eq!(
        message,
        "GitHub gave no clear answer, so the approval may be there: no answer. \
         Press Approve again: it looks first and sends no second one"
    );
}

#[test]
fn an_approval_that_never_reached_github_says_it_was_not_taken() {
    let (code, message, offer) = answered(
        "approve-unreached",
        Wrote::Unreached(Why("no route".into())),
    );

    assert_eq!(code, 502, "{message}");
    assert_eq!(offer.as_deref(), Some("a000301"));
    assert_eq!(message, "GitHub did not take the approval: no route");
}

#[test]
fn an_approve_press_while_your_login_is_not_known_brings_the_offer_back_and_says_why() {
    let mut w = World::new("approve-no-login");
    offered(&mut w, "a000301");
    let mut mocks = Mocks::default();
    mocks.host.expect_login().returning(|_| {
        Err(Unread {
            reach: Reach::Lost,
            why: "no answer".into(),
        })
    });
    mocks
        .host
        .expect_approve()
        .withf(|repo, _, _| repo.me.is_none())
        .times(1)
        .returning(|_, _, _| {
            Wrote::Unreached(Why(
                "your reviews on the PR could not be read: your login is not known".into(),
            ))
        });

    let (code, said) = w.ctx(|state_dir, _, _, ctx| {
        Approve::of(state_dir, Ok(&mocks.host))
            .with_resolve_login(true)
            .press(
                ctx,
                &json!({"repo": "orders", "pr": 301, "head": "a000301"}),
            )
    });

    assert_eq!(code, 502, "{said}");
    assert_eq!(
        said["message"],
        "GitHub did not take the approval: \
         your reviews on the PR could not be read: your login is not known"
    );
    assert_eq!(
        Claim::offered(&w.conn, KEY).unwrap().as_deref(),
        Some("a000301")
    );
}

#[test]
fn a_newer_offer_written_meanwhile_stays_when_github_refuses() {
    let mut w = World::new("approve-newer-offer");
    offered(&mut w, "a000301");
    let asked = asked(&mut w, "a000301");
    let taken = w.ctx(|_, _, _, ctx| Approve::take(ctx, &asked)).unwrap();
    Claim::offer(&mut w.conn, KEY, Some("b000302")).unwrap();

    let (code, _) = w.ctx(|_, _, _, ctx| Approve::put_back(ctx, &asked, &taken, "HTTP 422"));

    assert_eq!(code, 502);
    assert_eq!(
        Claim::offered(&w.conn, KEY).unwrap().as_deref(),
        Some("b000302")
    );
}

#[test]
fn a_dropped_approval_comes_back_on_a_refusal_and_goes_once_it_lands() {
    let mut w = World::new("approve-dropped");
    offered(&mut w, "a000301");
    Claim::offer(&mut w.conn, KEY, None).unwrap();
    Claim::drop_approval(&mut w.conn, KEY, Some("a000301")).unwrap();
    let mut mocks = Mocks::default();
    let mut seq = mockall::Sequence::new();
    mocks
        .host
        .expect_approve()
        .times(1)
        .in_sequence(&mut seq)
        .returning(|_, _, _| Wrote::Refused(Why("HTTP 422".into())));
    mocks
        .host
        .expect_approve()
        .times(1)
        .in_sequence(&mut seq)
        .returning(|_, _, _| Wrote::Done("r1".into()));

    let (refused, said) = press(&mut w, Ok(&mocks.host), "a000301");
    assert_eq!(refused, 502, "{said}");
    assert_eq!(
        Claim::dropped(&w.conn, KEY).unwrap().as_deref(),
        Some("a000301")
    );
    assert_eq!(Claim::offered(&w.conn, KEY).unwrap(), None);

    let (landed, said) = press(&mut w, Ok(&mocks.host), "a000301");
    assert_eq!(landed, 200, "{said}");
    assert_eq!(Claim::dropped(&w.conn, KEY).unwrap(), None);
}

#[test]
fn a_put_back_that_fails_says_so_after_githubs_reason() {
    let mut w = World::new("approve-put-back-fails");
    offered(&mut w, "a000301");
    let asked = asked(&mut w, "a000301");
    let taken = w.ctx(|_, _, _, ctx| Approve::take(ctx, &asked)).unwrap();
    prw_store::testhelp::TestDb::rename_table(&w.state_dir().db(), "serve", "serve_gone").unwrap();

    let refused = ApproveRule::land_error_message("HTTP 422");
    let (code, said) = w.ctx(|_, _, _, ctx| Approve::put_back(ctx, &asked, &taken, &refused));

    assert_eq!(code, 502, "{said}");
    assert_eq!(said["ok"], false, "{said}");
    let message = said["message"].as_str().unwrap_or_default();
    assert!(
        message.contains("GitHub did not take the approval: HTTP 422"),
        "{said}"
    );
    assert!(message.contains("could not put Approve back"), "{said}");
    assert!(message.contains("no such table: serve"), "{said}");
}

#[test]
fn an_offer_that_cannot_be_spent_whole_is_left_as_it_was() {
    let mut w = World::new("approve-spend-fails");
    offered(&mut w, "a000301");
    Claim::drop_approval(&mut w.conn, KEY, Some("a000301")).unwrap();
    let ready = offered_at(&w);
    prw_store::testhelp::TestDb::refuse_deletes_of(
        &w.state_dir().db(),
        "serve",
        "%review-dropped%",
        "disk full",
    )
    .unwrap();
    let mut mocks = Mocks::default();
    mocks.host.expect_approve().times(0);

    let (code, said) = press(&mut w, Ok(&mocks.host), "a000301");

    assert_eq!(code, 500, "{said}");
    let message = said["message"].as_str().unwrap_or_default();
    assert!(message.contains("not approved"), "{said}");
    assert!(message.contains("disk full"), "{said}");
    assert_eq!(
        Claim::offered(&w.conn, KEY).unwrap().as_deref(),
        Some("a000301")
    );
    assert_eq!(offered_at(&w), ready);
    assert_eq!(
        Claim::dropped(&w.conn, KEY).unwrap().as_deref(),
        Some("a000301")
    );
}
