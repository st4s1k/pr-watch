use super::covered;

#[test]
fn a_span_counts_only_where_the_pass_ran() {
    let spans = [(0, 50), (90, 200)];
    assert_eq!(covered(spans.into_iter(), 40, 100), 10 + 10);
    assert_eq!(covered(spans.into_iter(), 60, 80), 0);
}

#[test]
fn a_sleep_inside_a_pause_counts_once() {
    let spans = [(100, 400), (200, 300), (350, 500)];
    assert_eq!(covered(spans.into_iter(), 0, 1000), 400);
}
