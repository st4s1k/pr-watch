use jiff::tz::TimeZone;
use prw_core::trace::Line;
use prw_dev::cmds::trace::TraceViews;
use std::fs;
use std::path::Path;

fn day() -> Vec<Line> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/trace-day.jsonl");
    let lines: Vec<Line> = fs::read_to_string(path)
        .unwrap()
        .lines()
        .filter_map(Line::parse)
        .collect();
    assert_eq!(lines.len(), 20);
    lines
}

fn views(lines: &[Line]) -> TraceViews<'_> {
    TraceViews {
        lines,
        zone: TimeZone::UTC,
    }
}

fn starts(rows: &[String]) -> Vec<String> {
    rows.iter()
        .map(|row| row.split(" · ").take(4).collect::<Vec<_>>().join(" · "))
        .collect()
}

#[test]
fn an_item_gives_its_spans_in_start_order_with_its_streams_and_hooks() {
    let rows = views(&day()).item("Dev tabs");
    assert_eq!(
        starts(&rows),
        [
            "08:00:00 · session:plan · 10 min · READY plan",
            "08:00:01 · stream · 10 min · -",
            "08:00:05 · hook:guard · 0.0 s · allow",
            "08:10:00 · session:build · 41 min · READY abc",
            "08:10:01 · stream · 41 min · -",
            "08:12:00 · hook:guard · 0.0 s · deny",
            "08:55:00 · cargo · 34 min · fail",
            "08:55:00 · wait:lock · 20 min · -",
            "09:30:00 · cargo · 10 min · fail",
            "09:45:00 · ship · 15 min · shipped",
        ]
    );
    assert_eq!(
        rows[7],
        "08:55:00 · wait:lock · 20 min · - · lane tools · what cargo of abc"
    );
    assert_eq!(views(&day()).item("dev-tabs-show-counts"), rows);
}

#[test]
fn a_session_gives_its_span_stream_and_hooks_by_name_or_sid() {
    let rows = views(&day()).session("20261208-081000-build");
    assert_eq!(
        starts(&rows),
        [
            "08:10:00 · session:build · 41 min · READY abc",
            "08:10:01 · stream · 41 min · -",
            "08:12:00 · hook:guard · 0.0 s · deny",
        ]
    );
    assert_eq!(views(&day()).session("s-build"), rows);
}

#[test]
fn sums_count_minutes_and_fails_by_lane_and_step() {
    assert_eq!(
        views(&day()).sums(),
        [
            "tools · cargo · 2 · 43.6 min · 2 failed",
            "tools · session:build · 1 · 41.0 min · 0 failed",
            "- · wait:gate · 1 · 30.0 min · 0 failed",
            "tools · wait:lock · 1 · 20.0 min · 0 failed",
            "tools · ship · 1 · 15.0 min · 0 failed",
            "tools · session:plan · 1 · 10.0 min · 0 failed",
            "app · session:build · 1 · 5.0 min · 1 failed",
            "app · hook:guard · 4 · 0.0 min · 0 failed",
            "- · reply · 1 · 0.0 min · 0 failed",
            "tools · hook:guard · 2 · 0.0 min · 0 failed",
            "- · agent · 1 · 0.0 min · 0 failed",
            "- · hook:size-reminder · 1 · 0.0 min · 0 failed",
        ]
    );
}

#[test]
fn slow_gives_the_longest_spans_first() {
    assert_eq!(
        starts(&views(&day()).slow(3)),
        [
            "08:10:00 · session:build · 41 min · READY abc",
            "08:55:00 · cargo · 34 min · fail",
            "10:00:00 · wait:gate · 30 min · gate open",
        ]
    );
}

#[test]
fn tokens_give_count_millions_and_dollars_by_kind() {
    assert_eq!(
        views(&day()).tokens(),
        [
            "session:build · 2 · 2.70 M · $5.80",
            "session:plan · 1 · 0.40 M · $1.20",
            "reply · 1 · 0.05 M · $0.20",
            "agent:Explore · 1 · 0.03 M · $0.05",
        ]
    );
}

#[test]
fn nested_spans_compute_non_overlapping_self_time() {
    let raw = [
        r#"2026-12-09T10:00:00Z {"name":"ship","ms":6000000,"id":"1.1","lane":"bugs","result":"shipped"}"#,
        r#"2026-12-09T10:00:01Z {"name":"cargo","ms":4800000,"id":"1.2","parent":"1.1","lane":"bugs","result":"pass"}"#,
        r#"2026-12-09T10:00:02Z {"name":"wait","ms":3000000,"id":"1.3","parent":"1.2","for":"lock","lane":"bugs"}"#,
    ]
    .join("\n");
    let lines: Vec<Line> = raw.lines().filter_map(Line::parse).collect();
    assert_eq!(
        views(&lines).sums(),
        [
            "bugs · wait:lock · 1 · 50.0 min · 0 failed",
            "bugs · cargo · 1 · 30.0 min · 0 failed",
            "bugs · ship · 1 · 20.0 min · 0 failed",
        ]
    );
}

#[test]
fn start_spans_sum_by_their_step() {
    let raw = [
        r#"2026-12-21T10:00:00Z {"name":"session","ms":600000,"id":"1.1","label":"build","stage":"build","lane":"tools"}"#,
        r#"2026-12-21T10:00:01Z {"name":"start","ms":180000,"id":"1.2","parent":"1.1","step":"quota"}"#,
        r#"2026-12-21T10:00:04Z {"name":"start","ms":120000,"id":"1.3","parent":"1.1","step":"room","picked":"none"}"#,
    ]
    .join("\n");
    let lines: Vec<Line> = raw.lines().filter_map(Line::parse).collect();
    assert_eq!(
        views(&lines).sums(),
        [
            "tools · session:build · 1 · 5.0 min · 0 failed",
            "- · start:quota · 1 · 3.0 min · 0 failed",
            "- · start:room · 1 · 2.0 min · 0 failed",
        ]
    );
}
