use super::*;
use crate::sessionworld::{World, KEY, NOW};
use mockall::predicate::eq;
use prw_core::session::ClientError;
use prw_pr::picture::Picture;

const REVIEW: &str = "orders-301-review";
const PLAN: &str = "plan-b";

fn world(mine: bool) -> World {
    let mut w = World::new("reported");
    w.live(REVIEW, Kind::Review, "working", NOW - 60);
    let sid: prw_types::SessionId = PLAN.parse().unwrap();
    let plan = Record {
        kind: Kind::Plan,
        key: prw_sessions::SessionKey::parse("ORD-5"),
        host: Some(sid.clone()),
        since: NOW - 600,
        began: NOW - 600,
        state: "starting".into(),
        ..Record::new(sid)
    };
    Record::claim(&mut w.conn, &plan, false).unwrap();
    w.picture(&Picture {
        key: KEY.into(),
        mine,
        ticket: Some("ORD-5".parse().unwrap()),
        ..Picture::default()
    });
    w
}

#[test]
fn a_report_of_a_private_review_reaches_the_story_s_session_once_with_its_words() {
    let mut w = world(true);
    let plan: prw_types::SessionId = PLAN.parse().unwrap();
    w.sessions
        .expect_send()
        .with(
            eq(plan),
            eq("ORD-5 review of #301 reported: the refused command broke the review (record r1)"),
        )
        .times(1)
        .returning(|_, _| Ok(()));
    let state_dir = w.state_dir();
    let told = Reported::of(&state_dir, &w.sessions).told(
        &w.conn,
        REVIEW,
        "r1",
        " the refused command broke the review\n",
    );
    assert_eq!(told.as_deref(), Some(PLAN));
}

#[test]
fn a_report_from_a_terminal_or_of_someone_elses_pr_tells_no_session() {
    let mut w = world(false);
    w.sessions.expect_send().times(0);
    let state_dir = w.state_dir();
    let reported = Reported::of(&state_dir, &w.sessions);
    assert_eq!(reported.told(&w.conn, REVIEW, "r1", "it broke"), None);
    assert_eq!(reported.told(&w.conn, "", "r2", "it broke"), None);
}

#[test]
fn a_report_the_session_did_not_take_is_told_to_nobody() {
    let mut w = world(true);
    w.sessions
        .expect_send()
        .times(1)
        .returning(|host, _| Err(ClientError::NotRunning(host.to_string())));
    let state_dir = w.state_dir();
    let told = Reported::of(&state_dir, &w.sessions).told(&w.conn, REVIEW, "r1", "it broke");
    assert_eq!(told, None);
}
