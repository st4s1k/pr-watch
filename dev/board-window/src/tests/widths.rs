use super::*;
use crate::tables::{col, Row};

#[test]
fn a_long_name_is_capped_at_200() {
    let ctx = Context::default();
    ctx.run_ui(Default::default(), |_| {})
        .textures_delta
        .clear(); // the fonts load on the first frame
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
