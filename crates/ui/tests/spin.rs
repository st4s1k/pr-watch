// The spinner: asks for a new frame every 33 ms while in view, none when scrolled away.
use egui::{Color32, ScrollArea, Ui};
use egui_kittest::Harness;
use prw_ui::spin::Spin;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// The soonest frame asked for over a few steps of a harness drawing `add`
fn soonest(add: impl FnMut(&mut Ui) + 'static) -> Duration {
    let mut h = Harness::new_ui(add);
    let seen = Arc::new(Mutex::new(Duration::MAX));
    let s = seen.clone();
    h.ctx.set_request_repaint_callback(move |i| {
        let mut s = s.lock().unwrap();
        *s = (*s).min(i.delay);
    });
    h.run_steps(4);
    let d = *seen.lock().unwrap();
    d
}

#[test]
fn a_spinner_in_view_asks_a_frame_every_33_ms() {
    let d = soonest(|ui| Spin::spinner(ui, 14.0, Color32::WHITE));
    assert!(
        (Duration::from_millis(25)..=Duration::from_millis(40)).contains(&d),
        "{d:?}"
    );
}

#[test]
fn a_spinner_scrolled_out_of_view_asks_no_frame() {
    let d = soonest(|ui| {
        ScrollArea::vertical().max_height(100.0).show(ui, |ui| {
            ui.add_space(500.0);
            Spin::spinner(ui, 14.0, Color32::WHITE);
        });
    });
    assert_eq!(d, Duration::MAX);
}
