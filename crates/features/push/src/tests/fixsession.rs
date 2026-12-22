use prw_core::session::Kind;
use prw_pr::call::REREAD_WHY;
use prw_pr::engine::PR;
use prw_pr::reread::Reread;

use crate::pushworld::{picture, World, KEY, NOW};

use super::*;

const MINUTE: i64 = 60;

#[test]
fn a_pr_taken_back_from_its_limit_has_70_new_minutes_in_fixing() {
    let mut world = World::new("limit-anew");
    world.pr(KEY, Pr::Fixing, picture("aaaa111"));
    world.session("fix-orders-167", Kind::Fix);
    prw_store::keep::Keep::on(&world.conn)
        .put_switch(KEY, prw_pr::autofix::SWITCH, true)
        .unwrap();
    let why = format!("{REREAD_WHY}the world agrees");
    world.enter_because(KEY, Pr::YourCall, &why);

    let taken_at = NOW + 90 * MINUTE;
    FixSession(KEY)
        .takes(&mut world.ctx(taken_at), &[])
        .unwrap();

    assert_eq!(world.state(KEY), Pr::Fixing);
    let mut read_again_after = |minutes: i64| {
        let ctx = world.ctx(taken_at + minutes * MINUTE);
        Reread::due(ctx.conn, ctx.reg, PR, KEY, true, &ctx.settings, ctx.now)
            .unwrap()
            .is_some()
    };
    assert!(!read_again_after(69));
    assert!(read_again_after(71));
}
