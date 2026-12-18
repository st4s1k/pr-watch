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
