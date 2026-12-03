use egui::{Color32, ScrollArea, Ui};
use egui_kittest::Harness;
use prw_ui::spin::Spin;
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn soonest(add: impl FnMut(&mut Ui) + 'static) -> Duration {
    let mut h = Harness::new_ui(add);
    let seen = Arc::new(Mutex::new(Duration::MAX));
    let s = Arc::clone(&seen);
    h.ctx.set_request_repaint_callback(move |i| {
        let mut s = s.lock().unwrap();
        *s = (*s).min(i.delay);
    });
    h.run_steps(4);
    let d = *seen.lock().unwrap();
    d
}

#[test]
fn a_spinner_in_view_asks_a_frame_every_100_ms() {
    let d = soonest(|ui| Spin::spinner(ui, 14.0, Color32::WHITE));
    assert!(
        (Duration::from_millis(90)..=Duration::from_millis(110)).contains(&d),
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
