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

#[test]
fn many_columns_shrink_to_fit_a_narrow_room() {
    let ctx = Context::default();
    ctx.run_ui(eframe::egui::RawInput::default(), |_| {})
        .textures_delta
        .clear();
    let rows = [Row {
        cells: vec![
            "1".into(),
            "every-queue-table-shows-the-model".into(),
            "Some title".into(),
            "urgent".into(),
            "XL".into(),
            "sonnet".into(),
            "medium".into(),
            "~1.2%".into(),
            "feature".into(),
        ],
        ..Row::default()
    }];
    let cols = [
        col("#", Cell::Number),
        col("Name", Cell::Name),
        col("Title", Cell::Title),
        col("Priority", Cell::Priority),
        col("Size", Cell::Letter),
        col("Model", Cell::Fixed),
        col("Effort", Cell::Fixed),
        col("Est.", Cell::Cost),
        col("Kind", Cell::Fixed),
    ];
    let room = 560.0;
    let w = Widths::new(&ctx, &rows).fit_all(&cols, room, 60.0);
    let gaps = u16::try_from(cols.len() - 1).map_or(0.0, f32::from) * GAP.x;
    let total: f32 = cols
        .iter()
        .enumerate()
        .filter(|(_, c)| c.cell != Cell::Title)
        .map(|(i, _)| w[i].max(MIN_COL))
        .sum::<f32>()
        + gaps
        + MIN_TITLE;
    assert!(
        total <= room + 0.5,
        "total {total} exceeds room {room}: {w:?}"
    );
}
