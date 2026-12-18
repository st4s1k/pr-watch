use prw_dev::{Recorder, BUSY_AFTER};
use std::time::{Duration, Instant};

use crate::common;
use common::{click, running, saved, settle, WIDE};

#[test]
fn a_read_that_began_before_a_press_does_not_paint_the_old_state_back() {
    let read = saved();
    let rec = Recorder::new();
    rec.takes(Duration::from_secs(1));
    let mut h = running(read.clone(), &rec, WIDE);
    click(&mut h, "Pause all", 0);
    click(&mut h, "usage", 0);
    assert!(
        h.state().snap.holds.pause.is_some(),
        "the press shows at once"
    );
    h.state_mut()
        .reading(Ok(std::sync::Arc::new(prw_dev::snapshot::Snapshot::of(
            &read,
        ))));
    assert!(
        h.state().snap.holds.pause.is_some(),
        "the press stays while its command runs"
    );
}

#[test]
fn a_running_press_is_busy_after_200_ms_and_not_before() {
    let rec = Recorder::new();
    let _hold = rec.hold();
    let mut h = running(saved(), &rec, WIDE);
    let before = Instant::now();
    click(&mut h, "Pause all", 0);
    click(&mut h, "usage", 0);
    let early = h.state().busy(&h.ctx, "Pause all");
    assert!(
        !early || before.elapsed() >= BUSY_AFTER,
        "no flicker for a quick command"
    );
    std::thread::sleep(Duration::from_millis(250));
    settle(&mut h);
    assert!(
        h.state().busy(&h.ctx, "Pause all"),
        "busy while the command runs"
    );
    assert!(!h.state().busy(&h.ctx, "Resume"), "another press is not");
}
