use egui::{CornerRadius, Pos2, Rect, Shape, Vec2};
use prw_ui::labelplate::LabelPlate;
use prw_ui::theme::{self, SPRING_NIGHT};
use prw_ui::themes::LIGHT;

#[test]
fn label_plate_bounds_expand_horizontally_by_row_gap_only() {
    let at = Pos2::new(40.0, 20.0);
    let size = Vec2::new(50.0, 14.0);
    let rect = LabelPlate::bounds(at, size);
    assert_eq!(
        rect,
        Rect::from_min_max(
            Pos2::new(40.0 - theme::ROW_GAP, 20.0),
            Pos2::new(90.0 + theme::ROW_GAP, 34.0),
        )
    );
}

#[test]
fn label_plate_paints_panel_backdrop_before_text_in_dark_and_light_themes() {
    for palette in [&SPRING_NIGHT, &LIGHT] {
        let mut harness =
            prw_ui::kit_harness::builder(palette, prw_ui::kit_harness::semibold_as_regular)
                .with_size(Vec2::new(200.0, 80.0))
                .build_ui(|ui| {
                    let t = theme::tokens(ui.ctx());
                    let galley = ui.painter().layout_no_wrap(
                        "API-214".into(),
                        theme::semibold(theme::MAP_KEY),
                        t.text,
                    );
                    let _ =
                        LabelPlate::paint(ui.painter(), t, Pos2::new(40.0, 24.0), galley, t.text);
                });
        harness.run_steps(2);
        let shapes = &harness.output().shapes;
        let text_idx = shapes
            .iter()
            .position(
                |clipped| matches!(&clipped.shape, Shape::Text(t) if t.galley.text() == "API-214"),
            )
            .expect("text painted");
        let text_rect = match &shapes[text_idx].shape {
            Shape::Text(text) => Rect::from_min_size(text.pos, text.galley.size()),
            _ => unreachable!(),
        };
        let want_rect = LabelPlate::bounds(text_rect.min, text_rect.size());
        let plate_idx = shapes[..text_idx].iter().position(|clipped| {
            matches!(
                &clipped.shape,
                Shape::Rect(rect)
                    if rect.fill == palette.panel
                        && rect.corner_radius == CornerRadius::same(theme::CONTROL_CORNER)
                        && (rect.rect.min - want_rect.min).length() <= 0.1
                        && (rect.rect.max - want_rect.max).length() <= 0.1
            )
        });
        assert!(
            plate_idx.is_some(),
            "expected t.panel backdrop plate before text in palette"
        );
    }
}
