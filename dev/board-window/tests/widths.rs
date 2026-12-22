use eframe::egui::{Context, FontId};
use prw_dev::tables::{Cell, Col};
use prw_dev::widths::*;
use prw_ui::theme::{regular, GAP, SMALL};

fn fit_all(w: &Widths<'_>, cols: &[Col], room: f32, slot: f32) -> Vec<f32> {
    let kept: Vec<usize> = (0..cols.len()).collect();
    w.fit_all_idx(cols, &kept, room, slot)
}

fn sync(state: &mut ColWidths, widths: &Widths<'_>, cols: &[Col], room: f32, slot: f32, gap: f32) {
    let kept: Vec<usize> = (0..cols.len()).collect();
    state.sync_drawn(widths, cols, &kept, room, slot, gap);
}
use prw_dev::tables::{col, Row};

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
        fit_all(&Widths::new(&ctx, &rows), &cols, 2000.0, 0.0),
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
    let w = fit_all(&Widths::new(&ctx, &rows), &cols, 2000.0, 0.0);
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
    let room = 600.0;
    let w = fit_all(&Widths::new(&ctx, &rows), &cols, room, 60.0);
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

#[test]
fn fit_exact_fills_room_and_drag_trades_width_within_bounds() {
    let ctx = Context::default();
    ctx.run_ui(eframe::egui::RawInput::default(), |_| {})
        .textures_delta
        .clear();
    let rows = [Row {
        cells: vec![
            "1".into(),
            "short-name".into(),
            "A title that should take the remaining room".into(),
            "High".into(),
        ],
        ..Row::default()
    }];
    let cols = [
        col("#", Cell::Number),
        col("Name", Cell::Name),
        col("Title", Cell::Title),
        col("Priority", Cell::Priority),
    ];
    let room = 600.0;
    let gap = GAP.x;
    let calc = Widths::new(&ctx, &rows);
    let mut state = ColWidths::default();
    sync(&mut state, &calc, &cols, room, 0.0, gap);
    let gaps = 3.0 * gap;
    assert!(
        (state.cols.iter().sum::<f32>() + gaps - room).abs() < 0.5,
        "exact width fills room: {:?}",
        state.cols
    );
    assert!(state.cols[2] >= MIN_TITLE);

    let before_title = state.cols[2];
    let before_prio = state.cols[3];
    assert!(state.drag(2, -40.0, &cols));
    assert!((state.cols[2] - (before_title - 40.0)).abs() < 0.1);
    assert!((state.cols[3] - (before_prio + 40.0)).abs() < 0.1);
    assert!((state.cols.iter().sum::<f32>() + gaps - room).abs() < 0.5);

    assert!(state.drag(2, 1000.0, &cols));
    assert!((state.cols[3] - MIN_COL).abs() < 0.1);
    assert!((state.cols.iter().sum::<f32>() + gaps - room).abs() < 0.5);

    assert!(state.drag(2, -1000.0, &cols));
    assert!((state.cols[2] - MIN_TITLE).abs() < 0.1);
    assert!((state.cols.iter().sum::<f32>() + gaps - room).abs() < 0.5);

    let want = calc.auto_fit(&cols[1], 1, false, 0.0);
    assert!(state.drag(1, -50.0, &cols));
    assert!(state.auto_fit(1, want, &cols));
    assert!((state.cols[1] - want).abs() < 0.5);
    assert!((state.cols.iter().sum::<f32>() + gaps - room).abs() < 0.5);

    sync(&mut state, &calc, &cols, 800.0, 0.0, gap);
    assert!(
        (state.cols.iter().sum::<f32>() + gaps - 800.0).abs() < 0.5,
        "refits when room changes: {:?}",
        state.cols
    );
}

#[test]
fn drawn_drops_minor_columns_last_first_when_narrow() {
    let ctx = Context::default();
    ctx.run_ui(eframe::egui::RawInput::default(), |_| {})
        .textures_delta
        .clear();
    let rows = [Row {
        cells: vec![
            "1".into(),
            "every-queue-table-shows-the-model".into(),
            "Some title that needs room".into(),
            "Urgent".into(),
            "XL".into(),
            "sonnet".into(),
            "medium".into(),
            "~1.2 %".into(),
            "feature".into(),
        ],
        ..Row::default()
    }];
    let cols = [
        col("#", Cell::Number),
        col("Name", Cell::Name),
        col("Title", Cell::Title),
        col("Priority", Cell::Priority),
        col("Size", Cell::Letter).minor(),
        col("Model", Cell::Fixed).minor(),
        col("Effort", Cell::Fixed).minor(),
        col("Est.", Cell::Cost).minor(),
        col("Kind", Cell::Fixed),
    ];
    let calc = Widths::new(&ctx, &rows);
    let narrow = calc.drawn(&cols, 560.0, 0.0, GAP.x);
    let narrow_names: Vec<&str> = narrow.iter().map(|&i| cols[i].name).collect();
    assert_eq!(narrow_names, ["#", "Name", "Title", "Priority", "Kind"]);
    let drawn_cols: Vec<Col> = narrow.iter().map(|&i| cols[i]).collect();
    let widths = calc.fit_exact_idx(&drawn_cols, &narrow, 560.0, 0.0, GAP.x);
    assert!(
        widths[2] >= TITLE - 0.5,
        "Title width {} < {TITLE}: {widths:?}",
        widths[2]
    );
    assert_eq!(
        calc.drawn(&cols, 1600.0, 0.0, GAP.x),
        (0..9).collect::<Vec<_>>()
    );

    let no_minor = [
        col("#", Cell::Number),
        col("Name", Cell::Name),
        col("Title", Cell::Title),
        col("Priority", Cell::Priority),
    ];
    assert_eq!(calc.drawn(&no_minor, 300.0, 0.0, GAP.x), [0, 1, 2, 3]);
}
