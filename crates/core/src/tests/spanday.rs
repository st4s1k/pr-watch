use super::*;

fn line(span: &str, ms: f64) -> String {
    format!("2026-12-08T09:00:00Z {{\"ms\":{ms},\"span\":\"{span}\"}}\n")
}

#[test]
fn the_day_reads_count_p95_max_and_over_per_span() {
    let mut text = String::new();
    for ms in 1..=20 {
        text.push_str(&line("github.call", f64::from(ms)));
    }
    text.push_str(&line("check.round", 130_000.0));
    text.push_str("not a line\n");
    text.push_str(&line("check.round", 60_000.0));
    let day = SpanDay::read("2026-12-08", &text);
    assert_eq!(day.day.as_deref(), Some("2026-12-08"));
    let github = day
        .spans
        .iter()
        .find(|row| row.span == "github.call")
        .unwrap();
    assert_eq!(
        (github.count, github.p95_ms, github.max_ms),
        (20, 19.0, 20.0)
    );
    assert_eq!(github.over, 0);
    let round = day
        .spans
        .iter()
        .find(|row| row.span == "check.round")
        .unwrap();
    assert_eq!((round.count, round.over), (2, 1));
    assert_eq!(round.budget_ms, Some(120_000.0));
    assert_eq!(day.slowest.len(), 5);
    assert_eq!(day.slowest[0]["ms"], 130_000.0);
}

#[test]
fn a_span_with_no_budget_has_none() {
    let day = SpanDay::read("2026-12-08", &line("window.lag", 3000.0));
    assert_eq!(day.spans[0].budget_ms, None);
    assert_eq!(day.spans[0].over, 0);
}

#[test]
fn a_file_with_no_span_gives_an_empty_day() {
    let day = SpanDay::read("2026-12-08", "");
    assert!(day.spans.is_empty() && day.slowest.is_empty());
}
