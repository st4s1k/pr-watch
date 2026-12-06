use super::*;
use crate::sessionworld::{World, KEY, NOW};
use prw_core::session::Kind as SessionKind;

const ID: &str = "orders-301-review";

fn claimed(w: &mut World) {
    Claim::take(&mut w.conn, KEY, &Claim::new(ID, "h301", "ann", NOW), false).unwrap();
}

#[test]
fn a_hung_pass_ends_its_session_once_and_lets_go_of_its_claims() {
    let mut w = World::new("hung");
    w.running(ID);
    w.live(ID, SessionKind::Review, "idle", NOW - 900);
    claimed(&mut w);
    w.gone_on_end();
    w.ends(ID, 1);
    w.ctx(|state_dir, sessions, programs, ctx| {
        Hung::of(state_dir, sessions, programs)
            .end_running(ctx, KEY, PassEvent::Hung, Who::App, StopCause::NoAnswer)
            .unwrap();
        assert_eq!(
            ReviewPass::of(KEY).state(ctx).unwrap().as_deref(),
            Some("ended")
        );
    });
    assert_eq!(
        Record::get(&w.conn, &ID.parse().unwrap())
            .unwrap()
            .unwrap()
            .state,
        "ended"
    );
    assert_eq!(
        Claim::of_session(&w.conn, ID).unwrap(),
        Vec::<String>::new()
    );
}

#[test]
fn a_pass_whose_session_ended_already_ends_no_session() {
    let mut w = World::new("gone");
    w.running(ID);
    w.live(ID, SessionKind::Review, "ended", NOW - 900);
    w.ends(ID, 0);
    w.ctx(|state_dir, sessions, programs, ctx| {
        Hung::of(state_dir, sessions, programs)
            .end_running(ctx, KEY, PassEvent::Stop, Who::You, StopCause::StopPressed)
            .unwrap();
    });
}

fn with_lock(w: &mut World) {
    Lock {
        id: "9001".into(),
        session: ID.into(),
        head: "abc123".into(),
        step: 3,
        began: NOW - 600,
        at: NOW - 120,
        ..Lock::default()
    }
    .put(&mut w.conn, KEY)
    .unwrap();
}

#[test]
fn first_time_limit_stop_records_retry_and_second_stop_records_final() {
    let mut w = World::new("limit-retry");
    w.watched();
    w.running(ID);
    w.live(ID, SessionKind::Review, "working", NOW - 60);
    with_lock(&mut w);
    w.gone_on_end();
    w.ends(ID, 2);
    w.ctx(|state_dir, sessions, programs, ctx| {
        ctx.now = NOW + 4 * 3600;
        Hung::of(state_dir, sessions, programs).run(ctx).unwrap();
    });
    assert_eq!(
        Lock::get(&w.conn, KEY).unwrap().unwrap().stop,
        Some(StopCause::TimeLimitRetry)
    );

    w.ctx(|_, _, _, ctx| {
        let pass = ReviewPass::of(KEY);
        pass.advance(ctx, PassEvent::Start, Who::App).unwrap();
        pass.started(ctx, ID, false).unwrap();
    });
    w.conn
        .execute("UPDATE sessions SET state = 'working' WHERE id = ?1", [ID])
        .unwrap();
    w.ctx(|state_dir, sessions, programs, ctx| {
        ctx.now = NOW + 4 * 3600;
        Hung::of(state_dir, sessions, programs).run(ctx).unwrap();
    });
    assert_eq!(
        Lock::get(&w.conn, KEY).unwrap().unwrap().stop,
        Some(StopCause::TimeLimitFinal)
    );
}

#[test]
fn idle_stop_records_no_answer() {
    let mut w = World::new("idle-stop");
    w.watched();
    w.running(ID);
    w.live(ID, SessionKind::Review, "idle", NOW - 7200);
    with_lock(&mut w);
    w.gone_on_end();
    w.ends(ID, 1);
    w.ctx(|state_dir, sessions, programs, ctx| {
        Hung::of(state_dir, sessions, programs).run(ctx).unwrap();
    });
    assert_eq!(
        Lock::get(&w.conn, KEY).unwrap().unwrap().stop,
        Some(StopCause::NoAnswer)
    );
}
