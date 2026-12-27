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

fn round(ms: f64, fields: &str) -> String {
    format!("2026-12-17T09:00:00Z {{\"ms\":{ms},\"span\":\"check.round\"{fields}}}\n")
}

fn rest(rest_ms: f64, rest_cpu_ms: f64) -> String {
    format!(",\"rest_ms\":{rest_ms},\"rest_cpu_ms\":{rest_cpu_ms}")
}

fn weighed_day() -> String {
    let mut text = String::new();
    for (index, ms) in (1..=20).map(|n| f64::from(n) * 1000.0).enumerate() {
        let rests = match index {
            0 => rest(1000.0, 10.0),
            1 => rest(1000.0, 20.0),
            2 => rest(1000.0, 500.0),
            3 => rest(0.0, 5.0),
            _ => String::new(),
        };
        let fields = format!(",\"cpu_ms\":{ms},\"mem_mb\":{}{rests}", 100 + index + 1);
        text.push_str(&round(ms, &fields));
    }
    for _ in 0..5 {
        text.push_str(&round(30_000.0, ""));
    }
    text
}

#[test]
fn the_weight_of_a_day_is_worked_out_from_its_rounds() {
    let day = SpanDay::read("2026-12-17", &weighed_day());
    let weight = day.weight.unwrap();
    assert_eq!(weight.rest_cpu_pct, Some(2.0));
    assert_eq!(weight.round_cpu_p95_ms, Some(19_000.0));
    assert_eq!(weight.mem_p95_mb, Some(119.0));
    assert_eq!(weight.mem_max_mb, Some(120.0));
    assert_eq!(weight.round_within_20s_pct, Some(80.0));
}

#[test]
fn a_span_row_has_its_median() {
    let day = SpanDay::read("2026-12-17", &weighed_day());
    let rounds = day
        .spans
        .iter()
        .find(|row| row.span == "check.round")
        .unwrap();
    assert_eq!(rounds.p50_ms, 13_000.0);
}

#[test]
fn a_round_that_is_a_first_after_a_start_is_no_rest_of_nothing() {
    let text = round(1000.0, ",\"cpu_ms\":50.0,\"mem_mb\":100.0");
    let weight = SpanDay::read("2026-12-17", &text).weight.unwrap();
    assert_eq!(weight.rest_cpu_pct, None);
    assert_eq!(weight.round_cpu_p95_ms, Some(50.0));
}

#[test]
fn a_rest_of_no_time_is_skipped() {
    let text = round(1000.0, &rest(0.0, 5.0)) + &round(1000.0, &rest(1000.0, 30.0));
    let weight = SpanDay::read("2026-12-17", &text).weight.unwrap();
    assert_eq!(weight.rest_cpu_pct, Some(3.0));
}

#[test]
fn weight_adds_child_cpu_to_round_and_rest_cpu_and_reads_old_lines_as_before() {
    let with_child = round(
        1000.0,
        ",\"cpu_ms\":100.0,\"child_cpu_ms\":250.0,\"rest_ms\":1000.0,\"rest_cpu_ms\":10.0,\"rest_child_cpu_ms\":40.0",
    );
    let weight = SpanDay::read("2026-12-19", &with_child).weight.unwrap();
    assert_eq!(weight.round_cpu_p95_ms, Some(350.0));
    assert_eq!(weight.rest_cpu_pct, Some(5.0));

    let without_child = round(
        1000.0,
        ",\"cpu_ms\":100.0,\"rest_ms\":1000.0,\"rest_cpu_ms\":10.0",
    );
    let old_weight = SpanDay::read("2026-12-19", &without_child).weight.unwrap();
    assert_eq!(old_weight.round_cpu_p95_ms, Some(100.0));
    assert_eq!(old_weight.rest_cpu_pct, Some(1.0));
}

#[test]
fn an_old_day_has_no_weight_and_no_versions_in_its_json() {
    let day = SpanDay::read(
        "2026-12-08",
        &(round(1000.0, "") + &line("window.frame", 120.0)),
    );
    assert!(day.weight.is_none() && day.versions.is_empty());
    let json = serde_json::to_value(&day).unwrap();
    assert!(
        json.get("weight").is_none() && json.get("versions").is_none(),
        "{json}"
    );
}

#[test]
fn each_version_of_a_day_has_its_own_numbers_and_the_newest_is_last() {
    let frame = |ms: f64, v: &str| {
        format!("2026-12-17T09:00:00Z {{\"ms\":{ms},\"span\":\"window.frame\",\"v\":\"{v}\"}}\n")
    };
    let text = [
        round(2000.0, ",\"v\":\"v1.442.10\",\"cpu_ms\":200.0"),
        round(1000.0, ",\"v\":\"v1.442.9\",\"cpu_ms\":100.0"),
        frame(150.0, "v1.442.10"),
        frame(60.0, "v1.442.10"),
        frame(90.0, "v1.442.9"),
        "2026-12-17T09:00:00Z {\"ms\":7.5,\"span\":\"page.read\",\"v\":\"v1.442.10\"}\n".into(),
        round(3000.0, ",\"cpu_ms\":300.0"),
        line("github.call", 5.0),
    ]
    .concat();
    let day = SpanDay::read("2026-12-17", &text);
    let names: Vec<_> = day.versions.iter().map(|one| one.v.as_str()).collect();
    assert_eq!(names, ["v1.442.9", "v1.442.10"]);
    let (old, new) = (&day.versions[0], &day.versions[1]);
    assert_eq!(old.weight.as_ref().unwrap().round_cpu_p95_ms, Some(100.0));
    assert_eq!(new.weight.as_ref().unwrap().round_cpu_p95_ms, Some(200.0));
    let frames = |one: &VersionDay| {
        one.spans
            .iter()
            .find(|row| row.span == "window.frame")
            .map(|row| (row.count, row.p50_ms, row.max_ms, row.over))
    };
    assert_eq!(frames(old), Some((1, 90.0, 90.0, 0)));
    assert_eq!(frames(new), Some((2, 60.0, 150.0, 1)));
    assert!(new.spans.iter().all(|row| row.span != "github.call"));
    assert!(new.spans.iter().any(|row| row.span == "page.read"));
    let totals = day
        .spans
        .iter()
        .find(|row| row.span == "check.round")
        .unwrap();
    assert_eq!(totals.count, 3);
    assert_eq!(day.weight.unwrap().round_cpu_p95_ms, Some(300.0));
}

#[test]
fn busy_mac_frames_stay_in_totals_without_incrementing_over() {
    let text = concat!(
        "2026-12-25T09:00:00Z ",
        "{\"ms\":526.6,\"own_ms\":4.0,\"busy\":true,\"span\":\"window.frame\",\"v\":\"v1.463.0\"}\n"
    );
    let day = SpanDay::read("2026-12-25", text);
    let row = day
        .spans
        .iter()
        .find(|row| row.span == "window.frame")
        .unwrap();
    assert_eq!(row.count, 1);
    assert_eq!(row.p50_ms, 526.6);
    assert_eq!(row.p95_ms, 526.6);
    assert_eq!(row.max_ms, 526.6);
    assert_eq!(row.over, 0);
    assert_eq!(row.budget_ms, Some(100.0));
    assert_eq!(day.versions[0].spans[0].over, 0);
    let json = serde_json::to_value(row).unwrap();
    let keys: Vec<&str> = json
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        keys,
        [
            "budget_ms",
            "count",
            "max_ms",
            "over",
            "p50_ms",
            "p95_ms",
            "span"
        ]
    );
}

#[test]
fn calm_and_own_over_budget_frames_increment_over() {
    let text = [
        "2026-12-25T09:00:00Z {\"ms\":150.0,\"own_ms\":4.0,\"busy\":false,\"span\":\"window.frame\"}\n",
        "2026-12-25T09:00:01Z {\"ms\":180.0,\"own_ms\":122.0,\"busy\":true,\"span\":\"window.frame\"}\n",
    ]
    .concat();
    let day = SpanDay::read("2026-12-25", &text);
    let row = day
        .spans
        .iter()
        .find(|row| row.span == "window.frame")
        .unwrap();
    assert_eq!(row.count, 2);
    assert_eq!(row.over, 2);
}
