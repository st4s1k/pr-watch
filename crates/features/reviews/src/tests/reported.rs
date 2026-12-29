use super::*;
use crate::sessionworld::{World, KEY, NOW};
use mockall::predicate::eq;
use prw_core::session::ClientError;
use prw_pr::picture::Picture;
use prw_store::store::SCHEMA;
use prw_store::testhelp::TestDb;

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

    let mut yours = world(true);
    yours.sessions.expect_send().times(0);
    let state_dir = yours.state_dir();
    let reported = Reported::of(&state_dir, &yours.sessions);
    assert_eq!(reported.told(&yours.conn, "", "r2", "it broke"), None);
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

fn set_state(conn: &mut prw_store::store::Db, id: &str, state: &str) {
    conn.write(|tx| tx.exec("UPDATE sessions SET state = ?2 WHERE id = ?1", [id, state]))
        .unwrap();
}

#[test]
fn a_report_to_a_session_at_a_prompt_is_kept_and_told_once_after_it() {
    let mut w = world(true);
    set_state(&mut w.conn, PLAN, "waits_for_approval");
    let plan: prw_types::SessionId = PLAN.parse().unwrap();
    w.sessions
        .expect_send()
        .with(
            eq(plan),
            eq("ORD-5 review of #301 reported: it broke (record r1)"),
        )
        .times(1)
        .returning(|_, _| Ok(()));
    let state_dir = w.state_dir();
    let reported = Reported::of(&state_dir, &w.sessions);

    let held = reported.told(&w.conn, REVIEW, "r1", "it broke");
    let kept = Reported::waits(&w.conn, "r1");
    reported.sweep(&w.conn);
    let still = Reported::waits(&w.conn, "r1");
    set_state(&mut w.conn, PLAN, "idle");
    reported.sweep(&w.conn);
    reported.sweep(&w.conn);

    assert_eq!(held, None);
    assert_eq!([kept, still], [Some(Wait::Approval); 2]);
    assert_eq!(Reported::waits(&w.conn, "r1"), None);
}

#[test]
fn a_kept_report_whose_story_session_ended_is_dropped_and_nothing_is_sent() {
    let mut w = world(true);
    set_state(&mut w.conn, PLAN, "waits_for_approval");
    w.sessions.expect_send().times(0);
    let state_dir = w.state_dir();
    let reported = Reported::of(&state_dir, &w.sessions);
    reported.told(&w.conn, REVIEW, "r1", "it broke");

    set_state(&mut w.conn, PLAN, "ended");
    reported.sweep(&w.conn);

    assert_eq!(Reported::waits(&w.conn, "r1"), None);
}

#[test]
fn a_report_to_a_session_whose_record_cannot_be_read_is_kept_and_told_once_after() {
    let mut w = world(true);
    let plan: prw_types::SessionId = PLAN.parse().unwrap();
    w.sessions
        .expect_send()
        .with(
            eq(plan),
            eq("ORD-5 review of #301 reported: it broke (record r1)"),
        )
        .times(1)
        .returning(|_, _| Ok(()));
    let state_dir = w.state_dir();
    let reported = Reported::of(&state_dir, &w.sessions);

    TestDb::set_schema(&state_dir.db(), SCHEMA + 1).unwrap();
    assert_eq!(reported.told(&w.conn, REVIEW, "r1", "it broke"), None);
    reported.sweep(&w.conn);
    TestDb::set_schema(&state_dir.db(), SCHEMA).unwrap();
    reported.sweep(&w.conn);
    reported.sweep(&w.conn);
}

#[test]
fn a_kept_report_stays_while_the_sessions_cannot_be_read_and_is_told_once_after() {
    let mut w = world(true);
    set_state(&mut w.conn, PLAN, "waits_for_approval");
    w.sessions.expect_send().times(1).returning(|_, _| Ok(()));
    let state_dir = w.state_dir();
    let reported = Reported::of(&state_dir, &w.sessions);
    reported.told(&w.conn, REVIEW, "r1", "it broke");
    set_state(&mut w.conn, PLAN, "idle");

    TestDb::rename_table(&state_dir.db(), "sessions", "sessions_gone").unwrap();
    reported.sweep(&w.conn);
    let unread = Reported::waits(&w.conn, "r1");
    TestDb::rename_table(&state_dir.db(), "sessions_gone", "sessions").unwrap();
    reported.sweep(&w.conn);
    reported.sweep(&w.conn);

    assert_eq!(unread, Some(Wait::Unread));
}

#[test]
fn a_report_made_while_the_sessions_cannot_be_read_is_kept_and_told_once_after() {
    let mut w = world(true);
    let plan: prw_types::SessionId = PLAN.parse().unwrap();
    w.sessions
        .expect_send()
        .with(
            eq(plan),
            eq("ORD-5 review of #301 reported: it broke\nat step 2 (record r1)"),
        )
        .times(1)
        .returning(|_, _| Ok(()));
    let state_dir = w.state_dir();
    let reported = Reported::of(&state_dir, &w.sessions);

    TestDb::rename_table(&state_dir.db(), "sessions", "sessions_gone").unwrap();
    let told = reported.told(&w.conn, REVIEW, "r1", "it broke\nat step 2\n");
    reported.sweep(&w.conn);
    TestDb::rename_table(&state_dir.db(), "sessions_gone", "sessions").unwrap();
    reported.sweep(&w.conn);
    reported.sweep(&w.conn);

    assert_eq!(told, None);
}

#[test]
fn a_report_of_no_review_made_while_the_sessions_cannot_be_read_is_told_to_nobody() {
    let mut w = world(true);
    w.sessions.expect_send().times(0);
    let state_dir = w.state_dir();
    let reported = Reported::of(&state_dir, &w.sessions);

    TestDb::rename_table(&state_dir.db(), "sessions", "sessions_gone").unwrap();
    reported.told(&w.conn, PLAN, "r1", "it broke");
    reported.told(&w.conn, "", "r2", "it broke");
    let unread = Reported::waits(&w.conn, "r1");
    TestDb::rename_table(&state_dir.db(), "sessions_gone", "sessions").unwrap();
    reported.sweep(&w.conn);

    assert_eq!(unread, None);
    assert_eq!(
        keep::Keep::on(&w.conn).notes("report-unread").unwrap(),
        Vec::new()
    );
}

fn permission_denied() -> ClientError {
    ClientError::Session {
        id: PLAN.into(),
        why: std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "Operation not permitted",
        ),
    }
}

#[test]
fn a_sandboxed_report_is_kept_without_an_error_and_told_once_by_sweep() {
    let mut w = world(true);
    let plan: prw_types::SessionId = PLAN.parse().unwrap();
    let mut replies = vec![Ok(()), Err(permission_denied())];
    w.sessions
        .expect_send()
        .with(
            eq(plan),
            eq("ORD-5 review of #301 reported: it broke (record r1)"),
        )
        .times(2)
        .returning(move |_, _| replies.pop().unwrap());
    let state_dir = w.state_dir();
    let reported = Reported::of(&state_dir, &w.sessions);

    let told = reported.told(&w.conn, REVIEW, "r1", "it broke");

    assert_eq!(told, None);
    assert!(prw_errors::Record::list(&w.conn, false).unwrap().is_empty());
    assert!(keep::Keep::on(&w.conn)
        .note_get("report-untold", "r1")
        .unwrap()
        .is_some());

    reported.sweep(&w.conn);
    reported.sweep(&w.conn);

    assert_eq!(
        keep::Keep::on(&w.conn)
            .note_get("report-untold", "r1")
            .unwrap(),
        None
    );
    assert!(prw_errors::Record::list(&w.conn, false).unwrap().is_empty());
}

#[test]
fn a_non_permission_send_error_in_told_records_a_warning_and_keeps_nothing() {
    let mut w = world(true);
    w.sessions.expect_send().times(1).returning(|host, _| {
        Err(ClientError::Session {
            id: host.to_string(),
            why: std::io::Error::new(std::io::ErrorKind::TimedOut, "no answer"),
        })
    });
    let state_dir = w.state_dir();
    let reported = Reported::of(&state_dir, &w.sessions);

    let told = reported.told(&w.conn, REVIEW, "r1", "it broke");
    let errors = prw_errors::Record::list(&w.conn, false).unwrap();

    assert_eq!(told, None);
    assert_eq!(
        keep::Keep::on(&w.conn)
            .note_get("report-untold", "r1")
            .unwrap(),
        None
    );
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].source, "report");
    assert_eq!(errors[0].severity, "warning");
    assert!(errors[0].message.contains("record r1"));
}

#[test]
fn a_permission_error_during_sweep_records_a_warning_and_drops_the_kept_report() {
    let mut w = world(true);
    w.sessions
        .expect_send()
        .times(2)
        .returning(|_, _| Err(permission_denied()));
    let state_dir = w.state_dir();
    let reported = Reported::of(&state_dir, &w.sessions);

    reported.told(&w.conn, REVIEW, "r1", "it broke");
    assert!(prw_errors::Record::list(&w.conn, false).unwrap().is_empty());

    reported.sweep(&w.conn);
    reported.sweep(&w.conn);

    let errors = prw_errors::Record::list(&w.conn, false).unwrap();
    assert_eq!(
        keep::Keep::on(&w.conn)
            .note_get("report-untold", "r1")
            .unwrap(),
        None
    );
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].source, "report");
    assert_eq!(errors[0].severity, "warning");
    assert!(errors[0].message.contains("record r1"));
}
