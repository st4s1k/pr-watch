use prw_pr::engine::PR;
use prw_pr::pr::Pr;
use prw_store::door::{Kept, ParkedLine};

use crate::world::{picture, Mocks, World, KEY, NOW};

use super::*;

#[test]
fn an_old_parked_line_is_unparked() {
    let mut world = World::new("old-park");
    world.pr(KEY, Pr::BehindMain, picture("old"));
    let line = "no move in 30 minutes: parked";
    ParkedLine {
        tbl: PR,
        key: KEY,
        line,
    }
    .park(&mut world.conn)
    .unwrap();
    let mocks = Mocks::default();
    let state_dir = world.state_dir.clone();
    let reread = Reread {
        parts: mocks.rebases(&state_dir),
    };
    reread.each(&mut world.ctx(NOW), KEY).unwrap();
    assert!(!Kept::read(&world.conn, PR, KEY).unwrap().unwrap().parked);
}

#[test]
fn reread_over_twenty_prs_takes_no_settings_stats() {
    let mut world = World::new("reread-stats");
    let mut found = Vec::new();
    for n in 1..=20 {
        let key = format!("orders#{n}");
        let mut pic = picture(&format!("head{n:02}"));
        pic.key = key.clone();
        world.pr(&key, Pr::BehindMain, pic.clone());
        found.push(pic);
    }
    let mocks = Mocks::default();
    let state_dir = world.state_dir.clone();
    let reread = Reread {
        parts: mocks.rebases(&state_dir),
    };
    let mut ctx = world.ctx(NOW);
    let mut round = ctx.round(&[], &[], &mut found);

    let before = prw_core::configkept::ConfigKept::stats();
    reread.run(&mut round);
    assert_eq!(prw_core::configkept::ConfigKept::stats() - before, 0);
}
