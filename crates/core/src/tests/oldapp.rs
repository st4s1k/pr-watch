use std::cell::Cell;

use super::OldApp;

#[test]
fn open_waits_until_the_old_pid_is_gone() {
    let paused = Cell::new(0u32);
    let old = OldApp::wait_with(|| paused.get() < 3, |_| paused.set(paused.get() + 1));
    assert_eq!((old, paused.get()), (OldApp::Gone, 3));
}

#[test]
fn open_runs_after_the_limit_when_the_pid_never_goes() {
    let paused = Cell::new(0u32);
    let old = OldApp::wait_with(|| true, |_| paused.set(paused.get() + 1));
    assert_eq!((old, paused.get()), (OldApp::StillRunning, 150));
}

#[test]
fn an_old_pid_that_goes_in_the_last_pause_is_gone() {
    let paused = Cell::new(0u32);
    let old = OldApp::wait_with(|| paused.get() < 150, |_| paused.set(paused.get() + 1));
    assert_eq!((old, paused.get()), (OldApp::Gone, 150));
}
