use super::*;
use crate::tables::{col, Row};

#[test]
fn a_long_name_is_capped_at_200() {
    let ctx = Context::default();
    ctx.run_ui(eframe::egui::RawInput::default(), |_| {})
        .textures_delta
        .clear();
    let rows = [Row {
        cells: vec!["m".repeat(70); 2],
        ..Row::default()
    }];
    let cols = [col("Name", Cell::Name), col("Waits for", Cell::Quiet)];
    assert!(Widths::text(&ctx, &rows[0].cells[0], FontId::monospace(12.0)) > 400.0);
    assert_eq!(
        Widths::new(&ctx, &rows).fit_all(&cols, 2000.0, 0.0),
        vec![CAP, CAP]
    );
}

#[test]
fn a_number_column_is_as_wide_as_its_header() {
    let ctx = Context::default();
    ctx.run_ui(eframe::egui::RawInput::default(), |_| {})
        .textures_delta
        .clear();
    let rows = [Row {
        cells: vec!["0".into(); 2],
        ..Row::default()
    }];
    let cols = [col("Items", Cell::Number), col("Estimate", Cell::Number)];
    let w = Widths::new(&ctx, &rows).fit_all(&cols, 2000.0, 0.0);
    for (i, c) in cols.iter().enumerate() {
        assert!(
            w[i] >= Widths::text(&ctx, c.name, regular(SMALL)) + SIDES,
            "{} gets {}",
            c.name,
            w[i]
        );
    }
}
