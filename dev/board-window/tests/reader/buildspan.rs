use prw_dev::reader::buildspan::span;
use prw_dev::reader::Kept;
use std::path::Path;

#[test]
fn span_falls_back_to_resumed_parked_start_line_for_full_title() {
    let lines = vec![
        "2026-12-11 10:00 [bugs] start: Full item title with extra context (from its parked build abc1234)".into(),
        "2026-12-11 10:01 [bugs] abc1234 parses".into(),
    ];
    let mut kept = Kept::default();
    let got = span(
        &mut kept,
        Path::new("."),
        &lines,
        "abc1234",
        1,
        "Full item title with",
    );
    assert_eq!(
        got.item.as_deref(),
        Some("Full item title with extra context")
    );
    assert!(got.from.is_some());
    assert!(got.to.is_none());
}
