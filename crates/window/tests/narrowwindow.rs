use crate::common;

use common::fixed::WORLD;
use common::watching::{window_sized, Watching};
use eframe::egui::{vec2, Pos2, Rect};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;
use prw_ui::collision;
use prw_ui::theme;
use prw_window::app::App;
use prw_window::myprs::MyPrs;
use prw_window::pane::Pane;

const NARROW_WIDTHS: [f32; 2] = [480.0, 520.0];
const HEIGHT: f32 = 900.0;

fn frame_rect(width: f32) -> Rect {
    Rect::from_min_size(Pos2::ZERO, vec2(width, HEIGHT))
}

fn assert_clean(harness: &Harness<'static, App>, width: f32) {
    collision::assert_no_collisions(&harness.ctx, &harness.output().shapes, frame_rect(width));
}

#[test]
fn detail_steps_have_no_overlap_at_480_and_520_window() {
    for width in NARROW_WIDTHS {
        let (prw, _) = Watching::new();
        let mut harness = window_sized(
            &format!("narrow-detail-{width}.json"),
            prw,
            vec2(width, HEIGHT),
        );
        let data = MyPrs::parse(WORLD).expect("valid my-prs world fixture");
        let step_names: Vec<String> = data.band.cards[0]
            .steps
            .iter()
            .map(|s| s.name.clone())
            .collect();
        assert_eq!(step_names.len(), 4);
        harness.state_mut().state.selected = data.band.cards.first().map(|c| c.key.clone());
        harness.state_mut().state.my_prs = Some(data);
        harness.state_mut().focus_pane(Pane::Detail);
        harness.run_steps(6);

        assert_clean(&harness, width);

        let rects: Vec<Rect> = step_names
            .iter()
            .map(|name| harness.get_by_label(name).rect())
            .collect();
        if harness
            .state()
            .pane_rect(Pane::Detail)
            .is_some_and(|r| r.width() < theme::COMPACT)
        {
            for pair in rects.windows(2) {
                assert!(
                    pair[1].top() >= pair[0].bottom() - 0.5,
                    "step {:?} did not stack below {:?} at {width}",
                    pair[1],
                    pair[0]
                );
            }
        }
    }
}
