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
            .end_running(ctx, KEY, PassEvent::Hung, Who::App)
            .unwrap();
        assert_eq!(
            ReviewPass::of(KEY).state(ctx).unwrap().as_deref(),
            Some("ended")
        );
    });
    assert_eq!(Record::get(&w.conn, ID).unwrap().unwrap().state, "ended");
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
            .end_running(ctx, KEY, PassEvent::Stop, Who::You)
            .unwrap();
    });
}
