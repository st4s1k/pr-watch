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

#[test]
fn press_failure_restores_old_state() {
    let rec = Recorder::new();
    rec.answers(Err("boom"));
    let hold = rec.hold();
    let mut h = running(saved(), &rec, WIDE);
    click(&mut h, "Pause all", 0);
    click(&mut h, "usage", 0);
    assert!(
        h.state().snap.holds.pause.is_some(),
        "the press shows at once"
    );
    drop(hold);
    common::wait_for(&mut h, &rec, 1);
    settle(&mut h);
    assert!(
        h.state().snap.holds.pause.is_none(),
        "failure puts the old state back"
    );
    assert!(!h.state().holding(), "failed hold was cleared");
}

#[test]
fn agreeing_reading_drops_overlay() {
    let read = saved();
    let rec = Recorder::new();
    let hold = rec.hold();
    let mut h = running(read.clone(), &rec, WIDE);
    click(&mut h, "Pause all", 0);
    click(&mut h, "usage", 0);
    drop(hold);
    common::wait_for(&mut h, &rec, 1);
    settle(&mut h);
    assert!(
        h.state().holding(),
        "overlay stays while readings do not agree yet"
    );
    let mut agreed = read;
    agreed["holds"]["pause"] = serde_json::json!({
        "by": "You",
        "since": { "Ok": "12:00" },
        "waiting_for": [],
        "why": ""
    });
    h.state_mut()
        .reading(Ok(std::sync::Arc::new(prw_dev::snapshot::Snapshot::of(
            &agreed,
        ))));
    assert!(
        !h.state().holding(),
        "a reading that agrees drops the overlay before HOLD elapses"
    );
}

#[test]
fn toggle_twice_in_flight_does_not_prune_second_press_on_stale_reading() {
    let read = saved();
    let rec = Recorder::new();
    let _hold = rec.hold();
    let mut h = running(read.clone(), &rec, WIDE);
    click(&mut h, "Pause all", 0);
    click(&mut h, "usage", 0);
    assert!(
        h.state().snap.holds.pause.is_some(),
        "first press shows Pause overlay"
    );
    click(&mut h, "Resume all", 0);
    assert!(
        h.state().snap.holds.pause.is_none(),
        "second press clears Pause in overlay"
    );
    h.state_mut()
        .reading(Ok(std::sync::Arc::new(prw_dev::snapshot::Snapshot::of(
            &read,
        ))));
    assert!(
        h.state().snap.holds.pause.is_none(),
        "stale pre-press reading must not prune in-flight Resume and flip back to Pause"
    );
}
