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

#[test]
fn a_spinner_under_reduced_motion_draws_ellipsis_and_asks_no_frame() {
    let run = |reduced: bool| -> (Duration, bool) {
        let ctx = egui::Context::default();
        prw_ui::theme::install(&ctx, &prw_ui::theme::SPRING_NIGHT);
        prw_ui::theme::set_reduced_motion(&ctx, reduced);
        let mut last = None;
        for _ in 0..3 {
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    Spin::spinner(ui, 14.0, Color32::WHITE);
                });
            });
            out.textures_delta.clear();
            let delay = out
                .viewport_output
                .values()
                .next()
                .map_or(Duration::MAX, |o| o.repaint_delay);
            let has_ellipsis = out.shapes.iter().any(|clipped| match &clipped.shape {
                egui::Shape::Text(text) => text.galley.text().contains('\u{2026}'),
                egui::Shape::Vec(items) => items.iter().any(|shape| match shape {
                    egui::Shape::Text(text) => text.galley.text().contains('\u{2026}'),
                    _ => false,
                }),
                _ => false,
            });
            last = Some((delay, has_ellipsis));
        }
        last.unwrap()
    };

    let (reduced_delay, reduced_ellipsis) = run(true);
    assert_eq!(reduced_delay, Duration::MAX);
    assert!(reduced_ellipsis);

    let (full_delay, full_ellipsis) = run(false);
    assert!(full_delay < Duration::from_secs(1));
    assert!(!full_ellipsis);
}
