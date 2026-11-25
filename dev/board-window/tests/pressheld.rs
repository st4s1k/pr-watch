// A press stays as pressed until its command answers, and a running press greys its button (src/hold.rs).
use prw_dev::Recorder;
use std::time::Duration;

mod common;
use common::{click, holds_of, running, saved, settle, WIDE};

#[test]
fn a_read_that_began_before_a_press_does_not_paint_the_old_state_back() {
    let read = saved();
    let rec = Recorder::new();
    rec.takes(Duration::from_secs(1));
    let mut h = running(read.clone(), &rec, WIDE);
    click(&mut h, "Pause all", 0);
    assert!(
        holds_of(&h.state().read).pause.is_some(),
        "the press shows at once"
    );
    h.state_mut().reading(Ok(read)); // a read from before the press lands
    assert!(
        holds_of(&h.state().read).pause.is_some(),
        "the press stays while its command runs"
    );
}

#[test]
fn a_running_press_is_busy_after_200_ms_and_not_before() {
    let rec = Recorder::new();
    rec.takes(Duration::from_secs(2));
    let mut h = running(saved(), &rec, WIDE);
    click(&mut h, "Pause all", 0); // its button then says Resume: the press's words are what is asked
    assert!(
        !h.state().busy(&h.ctx, "Pause all"),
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
