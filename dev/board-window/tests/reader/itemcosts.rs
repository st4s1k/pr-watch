use jiff::Timestamp;
use prw_dev::cmds::devhome::DevHome;
use prw_dev::reader::buildcosts::Built;
use prw_dev::reader::estimate::{CostUnit, Estimate};
use prw_dev::reader::itemcosts::{self, *};
use prw_dev::reader::items::Item;
use prw_dev::reader::prices::Prices;
use prw_dev::reader::quota;
use prw_dev::reader::sessionlog::SessionLog;
use prw_dev::reader::sources::{Pool, Step, Way};
use prw_dev::reader::Kept;
use serde_json::json;
use std::sync::Arc;

fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

fn item(id: &str, size: &str) -> Item {
    serde_json::from_value(json!({
        "id": id, "title": id, "size": size, "kind": "behaviour", "lane": "tools",
    }))
    .unwrap()
}

fn shipped(size: &str, kind: &str, day: u32, real: Option<f64>, est_pct: f64) -> ItemCost {
    ItemCost {
        size: size.into(),
        kind: kind.into(),
        shipped: format!("2026-12-{day:02}T10:00:00Z"),
        real_units: real,
        real_pct: real.map(|r| r / 10.0),
        estimate_pct: Some(est_pct),
        ..ItemCost::default()
    }
}

fn with(rows: Vec<(String, ItemCost)>) -> Costs {
    rows.into_iter().collect()
}

#[test]
fn a_started_item_writes_one_row_and_a_second_start_keeps_the_first_estimate() {
    let mut rec = Costs::new();
    let it = item("a", "M");
    start(
        &mut rec,
        &it,
        "1-plan.txt",
        Some(5.0),
        Some(10.0),
        at("2026-12-01T10:00:00Z"),
    );
    start(
        &mut rec,
        &it,
        "2-build.txt",
        Some(9.0),
        Some(10.0),
        at("2026-12-01T11:00:00Z"),
    );
    start(
        &mut rec,
        &it,
        "2-build.txt",
        Some(9.0),
        Some(10.0),
        at("2026-12-01T11:00:00Z"),
    );
    assert_eq!(rec.len(), 1);
    let row = &rec["a"];
    assert_eq!(row.estimate_units, Some(5.0));
    assert_eq!(row.estimate_pct, Some(0.5));
    assert_eq!((row.size.as_str(), row.lane.as_str()), ("M", "tools"));
    assert_eq!(row.sessions, ["1-plan.txt", "2-build.txt"]);
}

#[test]
fn a_shipped_item_sums_plan_build_two_reviews_fix_and_rebase_once_each() {
    let mut rec = Costs::new();
    let it = item("a", "M");
    for name in [
        "plan",
        "build",
        "review1",
        "review2",
        "fix",
        "rebase",
        "same-as-build",
    ] {
        start(
            &mut rec,
            &it,
            name,
            Some(1.0),
            None,
            at("2026-12-01T10:00:00Z"),
        );
    }
    let sid = |name: &str| match name {
        "same-as-build" => "s-build".to_string(),
        other => format!("s-{other}"),
    };
    let units = |sid: &str| {
        Some(match sid {
            "s-plan" => 1.0,
            "s-build" => 4.0,
            "s-review1" | "s-review2" => 0.5,
            "s-fix" => 1.5,
            "s-rebase" => 0.25,
            _ => 100.0,
        })
    };
    ship(
        &mut rec,
        "a",
        at("2026-12-02T10:00:00Z"),
        Some(10.0),
        &sid,
        &units,
    );
    assert_eq!(rec["a"].real_units, Some(7.75));
    assert_eq!(rec["a"].real_pct, Some(0.8));
    assert_eq!(rec["a"].shipped, "2026-12-02T10:00:00Z");
}

#[test]
fn a_session_with_no_figure_leaves_the_real_cost_empty() {
    let mut rec = Costs::new();
    start(
        &mut rec,
        &item("a", "S"),
        "x",
        None,
        None,
        at("2026-12-01T10:00:00Z"),
    );
    ship(
        &mut rec,
        "a",
        at("2026-12-02T10:00:00Z"),
        Some(10.0),
        &|_| "sid".into(),
        &|_| None,
    );
    assert_eq!(rec["a"].real_units, None);
    assert_ne!(rec["a"].shipped, "");
}

#[test]
fn an_item_in_parts_is_one_row_at_its_size() {
    let mut rec = Costs::new();
    let it = item("big", "L");
    for part in ["p1", "p2", "p3"] {
        start(
            &mut rec,
            &it,
            part,
            Some(3.0),
            None,
            at("2026-12-01T10:00:00Z"),
        );
    }
    assert_eq!(rec.len(), 1);
    assert_eq!(rec["big"].size, "L");
    assert_eq!(rec["big"].sessions.len(), 3);
}

fn twelve(size: &str) -> Costs {
    with(
        (1..=12)
            .map(|n| {
                (
                    format!("i{n}"),
                    shipped(size, "behaviour", n, Some(f64::from(n)), 1.0),
                )
            })
            .collect(),
    )
}

#[test]
fn the_estimate_is_the_median_of_the_last_10_shipped_of_the_size() {
    let mut rec = twelve("M");
    rec.insert(
        "other".into(),
        shipped("S", "behaviour", 20, Some(500.0), 1.0),
    );
    assert_eq!(
        estimate(&rec, &[], Step::Subscription, "M", "behaviour", ("", "")),
        Some(7.5)
    );
}

#[test]
fn fewer_than_10_use_what_there_is() {
    let rec = with(vec![
        ("a".into(), shipped("M", "behaviour", 1, Some(2.0), 1.0)),
        ("b".into(), shipped("M", "behaviour", 2, Some(4.0), 1.0)),
        ("c".into(), shipped("M", "behaviour", 3, Some(9.0), 1.0)),
    ]);
    assert_eq!(
        estimate(&rec, &[], Step::Subscription, "M", "behaviour", ("", "")),
        Some(4.0)
    );
}

#[test]
fn falls_back_size_kind_then_size_then_all_then_build_only() {
    let rec = with(vec![
        ("a".into(), shipped("M", "bug", 1, Some(6.0), 1.0)),
        ("b".into(), shipped("M", "behaviour", 2, Some(2.0), 1.0)),
        ("c".into(), shipped("L", "bug", 3, Some(30.0), 1.0)),
    ]);
    assert_eq!(
        estimate(&rec, &[], Step::Subscription, "M", "bug", ("", "")),
        Some(6.0)
    );
    assert_eq!(
        estimate(&rec, &[], Step::Subscription, "M", "feature", ("", "")),
        Some(4.0)
    );
    assert_eq!(
        estimate(&rec, &[], Step::Subscription, "XL", "bug", ("", "")),
        Some(6.0)
    );
    let built = [Built {
        units: 3.0,
        size: "S".into(),
        kind: "bug".into(),
        ..Built::default()
    }];
    assert_eq!(
        estimate(
            &Costs::new(),
            &built,
            Step::Subscription,
            "S",
            "bug",
            ("", "")
        ),
        Some(3.0)
    );
    assert_eq!(
        estimate(&Costs::new(), &[], Step::Subscription, "S", "bug", ("", "")),
        None
    );
}

#[test]
fn the_table_leaves_out_an_item_shipped_15_days_ago_and_a_size_with_none_shows_dash() {
    let rec = with(vec![
        ("new".into(), shipped("M", "bug", 16, Some(20.0), 1.5)),
        ("old".into(), shipped("M", "bug", 1, Some(90.0), 9.0)),
    ]);
    let rows = table(&rec, at("2026-12-16T09:00:00Z"), None);
    assert_eq!(rows.len(), 4);
    let m = rows.iter().find(|r| r.size == "M").unwrap();
    assert_eq!(
        (m.items, m.estimate.as_str(), m.real.as_str()),
        (1, "1.5 %", "2 %")
    );
    let s = rows.iter().find(|r| r.size == "S").unwrap();
    assert_eq!(
        (s.items, s.estimate.as_str(), s.real.as_str()),
        (0, "–", "–")
    );
}

#[test]
fn percent_stays_as_written_when_week_unit_changes() {
    let mut rec = Costs::new();
    start(
        &mut rec,
        &item("a", "M"),
        "x",
        Some(5.0),
        Some(10.0),
        at("2026-12-01T10:00:00Z"),
    );
    start(
        &mut rec,
        &item("a", "M"),
        "x",
        Some(5.0),
        Some(1.0),
        at("2026-12-01T10:00:00Z"),
    );
    assert_eq!(rec["a"].estimate_pct, Some(0.5));
}

#[test]
fn two_writers_at_once_lose_no_row() {
    let dir = std::env::temp_dir().join(format!("prw-itemcosts-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let tools = dir.join("tools");
    std::fs::create_dir_all(DevHome::of(&tools).join("state")).unwrap();
    let writers: Vec<_> = (0..8)
        .map(|n| {
            let tools = tools.clone();
            std::thread::spawn(move || {
                locked(&tools, || {
                    let mut rec = owned(&tools);
                    std::thread::sleep(std::time::Duration::from_millis(20));
                    rec.insert(format!("id{n}"), ItemCost::default());
                    save(&tools, &rec);
                })
                .unwrap();
            })
        })
        .collect();
    for w in writers {
        w.join().unwrap();
    }
    let rec = read(&mut Kept::default(), &tools);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(rec.len(), 8);
}

#[test]
fn with_no_shipped_item_on_record_the_table_has_no_rows() {
    let now = at("2026-12-16T09:00:00Z");
    assert_eq!(table(&Costs::new(), now, None), vec![]);
    let started = with(vec![("a".into(), ItemCost::default())]);
    assert_eq!(table(&started, now, None), vec![]);
}

#[test]
fn one_shipped_item_on_record_brings_the_table_even_when_older_than_two_weeks() {
    let rec = with(vec![(
        "old".into(),
        shipped("M", "bug", 1, Some(90.0), 9.0),
    )]);
    let rows = table(&rec, at("2026-12-31T09:00:00Z"), None);
    assert_eq!(rows.len(), 4);
    assert!(rows.iter().all(|r| r.items == 0));
}

fn units(size: &str, day: u32, est: Option<f64>, real: Option<f64>) -> ItemCost {
    ItemCost {
        size: size.into(),
        shipped: format!("2026-12-{day:02}T10:00:00Z"),
        estimate_units: est,
        real_units: real,
        ..ItemCost::default()
    }
}

#[test]
fn history_keeps_the_last_30_shipped_oldest_first_and_leaves_out_unshipped() {
    let mut rows: Vec<(String, ItemCost)> = (1..=32)
        .map(|d| (format!("i{d:02}"), units("S", d, Some(1.0), Some(1.0))))
        .collect();
    rows.push(("started".into(), ItemCost::default()));
    let h = history(&with(rows), Some(10.0));
    assert_eq!(h.rows.len(), 30);
    assert_eq!(h.rows[0].id, "i03");
    assert_eq!(h.rows[29].id, "i32");
}

#[test]
fn error_is_real_minus_estimate_over_estimate_in_units() {
    assert_eq!(
        Estimate::error_pct(Some(0.10), Some(0.15)).map(f64::round),
        Some(50.0)
    );
    assert_eq!(Estimate::error_pct(Some(0.2), Some(0.1)), Some(-50.0));
    let rec = with(vec![
        ("a".into(), units("S", 1, Some(0.1), Some(0.15))),
        ("b".into(), units("S", 2, Some(0.2), Some(0.1))),
        ("c".into(), units("S", 3, Some(1.0), Some(1.1))),
    ]);
    let h = history(&rec, Some(1.0));
    assert_eq!(h.median.map(f64::round), Some(10.0));
    assert_eq!(h.last10, h.median);
}

#[test]
fn a_row_not_measured_has_an_estimate_no_real_no_error_and_moves_no_median() {
    let rec = with(vec![
        ("a".into(), units("S", 1, Some(1.0), Some(-0.0))),
        ("b".into(), units("S", 2, Some(1.0), None)),
        ("c".into(), units("S", 3, Some(1.0), Some(2.0))),
    ]);
    let h = history(&rec, Some(10.0));
    assert_eq!(
        (h.rows[0].estimate, h.rows[0].real, h.rows[0].error),
        (Some(0.1), None, None)
    );
    assert_eq!(h.rows[1].real, None);
    assert_eq!(h.median, Some(100.0));
}

#[test]
fn a_missing_estimate_has_no_error() {
    assert_eq!(Estimate::error_pct(None, Some(1.0)), None);
    assert_eq!(Estimate::error_pct(Some(0.0), Some(1.0)), None);
}

#[test]
fn with_no_shipped_item_history_is_empty() {
    let rec = with(vec![("a".into(), ItemCost::default())]);
    assert_eq!(history(&rec, Some(1.0)), History::default());
}

#[test]
fn history_keeps_only_claude_subscription_items() {
    let rec = with(vec![
        ("sub".into(), units("S", 1, Some(1.0), Some(2.0))),
        (
            "agy".into(),
            ItemCost {
                source: "antigravity-gemini-subscription".into(),
                ..units("S", 2, Some(120_000.0), Some(150_000.0))
            },
        ),
        (
            "api".into(),
            ItemCost {
                source: "api".into(),
                ..units("S", 3, Some(5.0), Some(6.0))
            },
        ),
    ]);
    let h = history(&rec, Some(10.0));
    assert_eq!(h.rows.len(), 1);
    assert_eq!(h.rows[0].id, "sub");
    assert_eq!(h.rows[0].estimate, Some(0.1));
    assert_eq!(h.rows[0].real, Some(0.2));
}

#[test]
fn a_ship_with_no_session_id_leaves_real_none() {
    let mut rec = with(vec![(
        "a".into(),
        ItemCost {
            sessions: vec!["x".into()],
            ..ItemCost::default()
        },
    )]);
    ship(
        &mut rec,
        "a",
        at("2026-12-02T10:00:00Z"),
        Some(1.0),
        &|_| String::new(),
        &|_| Some(1.0),
    );
    assert_eq!(rec["a"].real_units, None);
}

#[test]
fn the_table_shows_a_small_item_with_two_decimals() {
    let rec = with(vec![("a".into(), units("S", 16, Some(0.12), Some(0.12)))]);
    let rows = table(&rec, at("2026-12-16T09:00:00Z"), Some(1.0));
    let s = rows.iter().find(|r| r.size == "S").unwrap();
    assert_eq!((s.estimate.as_str(), s.real.as_str()), ("0.12 %", "0.12 %"));
}

#[test]
fn a_missing_estimate_shows_dash_and_stays_out_of_the_median() {
    let rec = with(vec![
        ("a".into(), units("S", 16, None, Some(0.5))),
        ("b".into(), units("S", 16, Some(0.0), Some(0.5))),
    ]);
    let rows = table(&rec, at("2026-12-16T09:00:00Z"), Some(1.0));
    let s = rows.iter().find(|r| r.size == "S").unwrap();
    assert_eq!(
        (s.items, s.estimate.as_str(), s.real.as_str()),
        (2, "–", "0.5 %")
    );
}

#[test]
fn four_shipped_l_items_use_at_least_their_real_median() {
    let rec = with(vec![
        ("a".into(), shipped("L", "bug", 1, Some(3.5), 0.1)),
        ("b".into(), shipped("L", "feature", 2, Some(3.9), 0.1)),
        ("c".into(), shipped("L", "feature", 3, Some(3.91), 0.1)),
        ("d".into(), shipped("L", "feature", 4, Some(4.2), 0.1)),
    ]);
    let built = [Built {
        units: 0.3,
        size: "L".into(),
        kind: "bug".into(),
        ..Built::default()
    }];
    assert_eq!(
        estimate(&rec, &built, Step::Subscription, "L", "bug", ("", "")),
        Some(Prices::round(3.905, 2))
    );
}

#[test]
fn one_shipped_xl_item_uses_its_real_cost_over_a_small_build_estimate() {
    let rec = with(vec![(
        "a".into(),
        shipped("XL", "feature", 1, Some(22.43), 0.1),
    )]);
    let built = [Built {
        units: 0.16,
        size: "XL".into(),
        kind: "feature".into(),
        ..Built::default()
    }];
    assert_eq!(
        estimate(&rec, &built, Step::Subscription, "XL", "feature", ("", "")),
        Some(22.43)
    );
}

#[test]
fn five_shipped_l_items_keep_todays_estimate() {
    let rec = with(vec![
        ("a".into(), shipped("L", "bug", 1, Some(1.0), 0.1)),
        ("b".into(), shipped("L", "feature", 2, Some(3.5), 0.1)),
        ("c".into(), shipped("L", "feature", 3, Some(3.9), 0.1)),
        ("d".into(), shipped("L", "feature", 4, Some(3.91), 0.1)),
        ("e".into(), shipped("L", "feature", 5, Some(4.2), 0.1)),
    ]);
    let low = [Built {
        units: 0.3,
        size: "L".into(),
        kind: "bug".into(),
        ..Built::default()
    }];
    let high = [Built {
        units: 9.0,
        size: "L".into(),
        kind: "bug".into(),
        ..Built::default()
    }];
    assert_eq!(
        estimate(&rec, &low, Step::Subscription, "L", "bug", ("", "")),
        Some(1.0)
    );
    assert_eq!(
        estimate(&rec, &high, Step::Subscription, "L", "bug", ("", "")),
        Some(1.0)
    );
}

#[test]
fn none_shipped_for_size_or_empty_size_stays_unchanged() {
    let built = [Built {
        units: 0.3,
        size: "XL".into(),
        kind: "bug".into(),
        ..Built::default()
    }];
    assert_eq!(
        estimate(
            &Costs::new(),
            &built,
            Step::Subscription,
            "XL",
            "bug",
            ("", "")
        ),
        Some(0.3)
    );
    let rec = with(vec![
        ("a".into(), shipped("S", "bug", 1, Some(0.2), 0.1)),
        ("b".into(), shipped("L", "feature", 2, Some(4.0), 0.1)),
    ]);
    assert_eq!(
        estimate(&rec, &built, Step::Subscription, "XL", "bug", ("", "")),
        Some(2.1)
    );
    assert_eq!(
        estimate(&rec, &built, Step::Subscription, "", "bug", ("", "")),
        Some(2.1)
    );
}

#[test]
fn an_estimate_above_the_real_median_stays() {
    let rec = with(vec![
        ("a".into(), shipped("L", "bug", 1, Some(10.0), 0.1)),
        ("b".into(), shipped("L", "feature", 2, Some(3.5), 0.1)),
        ("c".into(), shipped("L", "feature", 3, Some(3.9), 0.1)),
        ("d".into(), shipped("L", "feature", 4, Some(4.2), 0.1)),
    ]);
    assert_eq!(
        estimate(&rec, &[], Step::Subscription, "L", "bug", ("", "")),
        Some(10.0)
    );
}

#[test]
fn in_flight_text_for_l_reads_usually_about_the_real_median_in_week_pct() {
    let rec = with(vec![
        ("a".into(), shipped("L", "bug", 1, Some(3.5), 0.1)),
        ("b".into(), shipped("L", "feature", 2, Some(3.9), 0.1)),
        ("c".into(), shipped("L", "feature", 3, Some(3.91), 0.1)),
        ("d".into(), shipped("L", "feature", 4, Some(4.2), 0.1)),
    ]);
    let usual = estimate(&rec, &[], Step::Subscription, "L", "bug", ("", ""));
    let text = prw_dev::flight::FlightPart::this_build_line(Some(0.1), usual, Some(1.0));
    assert_eq!(text, "about 0.1 %, usually about 3.9 %");
}

#[test]
fn round_trip_keeps_unknown_fields_in_item_costs() {
    let dir = std::env::temp_dir().join(format!("prw-itemcosts-unknown-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let tools = dir.join("tools");
    let state = DevHome::of(&tools).join("state");
    std::fs::create_dir_all(&state).unwrap();
    std::fs::write(
        state.join("item-costs.json"),
        r#"{"a":{"source":"subscription","size":"M","future_field":"kept"}}"#,
    )
    .unwrap();
    let rec = read(&mut Kept::default(), &tools);
    save(&tools, &rec);
    let raw: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(state.join("item-costs.json")).unwrap())
            .unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(raw["a"]["future_field"], json!("kept"));
}

#[test]
fn start_on_and_shipped_recover_empty_source_from_session_logs() {
    let dir = std::env::temp_dir().join(format!("prw-itemcosts-recover-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let tools = dir.join("tools");
    let home = DevHome::of(&tools);
    let state = home.join("state");
    let sessions = home.join("sessions");
    std::fs::create_dir_all(&state).unwrap();
    std::fs::create_dir_all(&sessions).unwrap();

    let agy = Step::Agy(Pool::Gemini, Way::Subscription);
    let mut started_rec = with(vec![(
        "started-empty".into(),
        ItemCost {
            size: "M".into(),
            kind: "behaviour".into(),
            ..ItemCost::default()
        },
    )]);
    start_on(
        &mut started_rec,
        agy,
        &item("started-empty", "M"),
        "20261206-040000-build.txt",
        &StartCost {
            units: None,
            unit: None,
            usd: None,
            quota_pct: None,
        },
        at("2026-12-06T04:00:00Z"),
    );
    assert_eq!(started_rec["started-empty"].source, agy.word());

    std::fs::write(
        sessions.join("20261206-041000-build.txt.source"),
        r#"{"source":"antigravity","step":"antigravity-gemini-subscription","model":"gemini-4-neon","effort":"high"}"#,
    )
    .unwrap();
    std::fs::write(
        sessions.join("20261206-041000-build.txt.sid"),
        "conv-recover\n",
    )
    .unwrap();
    std::fs::write(
        sessions.join("20261206-041000-build.txt.tokens"),
        "200000\n",
    )
    .unwrap();

    let seeded = with(vec![
        (
            "agy-empty".into(),
            ItemCost {
                size: "M".into(),
                kind: "behaviour".into(),
                sessions: vec!["20261206-041000-build.txt".into()],
                ..ItemCost::default()
            },
        ),
        (
            "no-logs".into(),
            ItemCost {
                size: "M".into(),
                kind: "behaviour".into(),
                sessions: vec!["20261206-042000-build.txt".into()],
                ..ItemCost::default()
            },
        ),
        (
            "backfill-agy".into(),
            ItemCost {
                size: "S".into(),
                kind: "bug".into(),
                shipped: "2026-12-06T03:00:00Z".into(),
                sessions: vec!["20261206-041000-build.txt".into()],
                ..ItemCost::default()
            },
        ),
        (
            "backfill-none".into(),
            ItemCost {
                size: "S".into(),
                kind: "bug".into(),
                shipped: "2026-12-06T03:00:00Z".into(),
                sessions: vec!["20261206-042000-build.txt".into()],
                ..ItemCost::default()
            },
        ),
    ]);
    save(&tools, &seeded);

    itemcosts::shipped(&tools, "agy-empty");
    itemcosts::shipped(&tools, "no-logs");

    let mut rec = read(&mut Kept::default(), &tools);
    assert_eq!(rec["agy-empty"].source, agy.word());
    assert!(rec["agy-empty"].real_units.is_some_and(|u| u > 0.0));
    assert_eq!(rec["no-logs"].source, "");
    assert_eq!(
        estimate(&rec, &[], agy, "M", "behaviour", ("", "")),
        rec["agy-empty"].real_units
    );

    backfill_quota_now(&mut Kept::default(), &tools, &mut rec);
    assert_eq!(rec["backfill-agy"].source, agy.word());
    assert!(rec["backfill-agy"].real_units.is_some_and(|u| u > 0.0));
    assert_eq!(rec["backfill-none"].source, "");

    let saved = read(&mut Kept::default(), &tools);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(saved["backfill-agy"].source, agy.word());
    assert_eq!(
        saved["backfill-agy"].real_units,
        rec["backfill-agy"].real_units
    );
    assert_eq!(saved["backfill-none"].source, "");
}

#[test]
fn histories_split_by_source_with_each_sources_unit() {
    let agy_claude = Step::Agy(Pool::Claude, Way::Subscription);
    let agy_gemini = Step::Agy(Pool::Gemini, Way::Subscription);
    let rec = with(vec![
        ("sub1".into(), units("S", 1, Some(1.0), Some(1.5))),
        ("sub2".into(), units("M", 2, Some(2.0), Some(1.8))),
        (
            "api1".into(),
            ItemCost {
                source: Step::Api.word().into(),
                size: "S".into(),
                shipped: "2026-12-03T10:00:00Z".into(),
                estimate_usd: Some(2.0),
                real_usd: Some(3.0),
                ..ItemCost::default()
            },
        ),
        (
            "api2".into(),
            ItemCost {
                source: Step::Api.word().into(),
                size: "M".into(),
                shipped: "2026-12-04T10:00:00Z".into(),
                estimate_usd: Some(4.0),
                real_usd: Some(4.0),
                ..ItemCost::default()
            },
        ),
        (
            "quota1".into(),
            ItemCost {
                source: agy_claude.word().into(),
                size: "S".into(),
                shipped: "2026-12-05T10:00:00Z".into(),
                estimate_quota_pct: Some(5.0),
                real_quota_pct: Some(6.0),
                ..ItemCost::default()
            },
        ),
        (
            "quota2".into(),
            ItemCost {
                source: agy_claude.word().into(),
                size: "M".into(),
                shipped: "2026-12-06T10:00:00Z".into(),
                estimate_quota_pct: Some(10.0),
                real_quota_pct: Some(10.0),
                ..ItemCost::default()
            },
        ),
        (
            "tok1".into(),
            ItemCost {
                source: agy_gemini.word().into(),
                size: "S".into(),
                shipped: "2026-12-07T10:00:00Z".into(),
                estimate_units: Some(0.5),
                real_units: Some(0.75),
                ..ItemCost::default()
            },
        ),
        (
            "tok2".into(),
            ItemCost {
                source: agy_gemini.word().into(),
                size: "M".into(),
                shipped: "2026-12-08T10:00:00Z".into(),
                estimate_units: Some(1.0),
                real_units: Some(0.9),
                ..ItemCost::default()
            },
        ),
        (
            "unshipped".into(),
            ItemCost {
                source: Step::Agy(Pool::Claude, Way::Api).word().into(),
                size: "S".into(),
                ..ItemCost::default()
            },
        ),
    ]);

    let all = histories(&rec, Some(10.0));
    assert_eq!(all.len(), 4);

    let sub = &all[Step::Subscription.short_name()];
    assert_eq!(sub.unit, CostUnit::ClaudeWeekPct);
    assert_eq!(sub.rows.len(), 2);
    assert_eq!(sub.rows[0].id, "sub1");
    assert_eq!(
        (sub.rows[0].estimate, sub.rows[0].real),
        (Some(0.1), Some(0.15))
    );
    assert_eq!(sub.rows[0].error.map(f64::round), Some(50.0));
    assert_eq!(sub.rows[1].error.map(f64::round), Some(-10.0));
    assert_eq!(sub.median.map(f64::round), Some(20.0));
    assert_eq!(sub.last10.map(f64::round), Some(20.0));

    let api = &all[Step::Api.short_name()];
    assert_eq!(api.unit, CostUnit::Dollars);
    assert_eq!(api.rows.len(), 2);
    assert_eq!(
        (api.rows[0].estimate, api.rows[0].real),
        (Some(2.0), Some(3.0))
    );
    assert_eq!(api.rows[0].error.map(f64::round), Some(50.0));
    assert_eq!(api.rows[1].error.map(f64::round), Some(0.0));
    assert_eq!(api.median.map(f64::round), Some(25.0));
    assert_eq!(api.last10.map(f64::round), Some(25.0));

    let quota = &all[agy_claude.short_name()];
    assert_eq!(quota.unit, CostUnit::QuotaPct);
    assert_eq!(quota.rows.len(), 2);
    assert_eq!(
        (quota.rows[0].estimate, quota.rows[0].real),
        (Some(5.0), Some(6.0))
    );
    assert_eq!(quota.rows[0].error.map(f64::round), Some(20.0));
    assert_eq!(quota.rows[1].error.map(f64::round), Some(0.0));
    assert_eq!(quota.median.map(f64::round), Some(10.0));
    assert_eq!(quota.last10.map(f64::round), Some(10.0));

    let tok = &all[agy_gemini.short_name()];
    assert_eq!(tok.unit, CostUnit::Tokens);
    assert_eq!(tok.rows.len(), 2);
    assert_eq!(
        (tok.rows[0].estimate, tok.rows[0].real),
        (Some(0.5), Some(0.75))
    );
    assert_eq!(tok.rows[0].error.map(f64::round), Some(50.0));
    assert_eq!(tok.rows[1].error.map(f64::round), Some(-10.0));
    assert_eq!(tok.median.map(f64::round), Some(20.0));
    assert_eq!(tok.last10.map(f64::round), Some(20.0));
}

fn agy_reading(at: i64, left: f64, refill: &str) -> quota::QuotaReading {
    quota::QuotaReading {
        at,
        limits: vec![quota::Limit {
            family: "Gemini".into(),
            span: quota::Span::Week,
            left: Some(left),
            refill: refill.into(),
        }],
    }
}

#[test]
fn three_small_agy_builds_across_one_percent_boundary_get_proportional_quota_pct() {
    let dir = std::env::temp_dir().join(format!("prw-itemcosts-agy-unit-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let tools = dir.join("tools");
    let home = DevHome::of(&tools);
    let state = home.join("state");
    let sessions = home.join("sessions");
    std::fs::create_dir_all(&state).unwrap();
    std::fs::create_dir_all(&sessions).unwrap();

    let agy = Step::Agy(Pool::Gemini, Way::Subscription);
    let weight = prw_dev::reader::transcripts::AGY_WEIGHT;
    let builds = [
        ("b1", "20261210-100100-build.txt", 0.2, 60),
        ("b2", "20261210-100300-build.txt", 0.3, 60),
        ("b3", "20261210-100500-build.txt", 0.5, 60),
    ];
    let mut t0 = i64::MAX;
    let mut rec = Costs::new();
    for (id, name, u, dur) in builds {
        let answer = sessions.join(name);
        std::fs::write(&answer, "READY abc1234 item\n").unwrap();
        std::fs::write(sessions.join(format!("{name}.sid")), format!("sid-{id}\n")).unwrap();
        std::fs::write(
            sessions.join(format!("{name}.source")),
            r#"{"source":"antigravity","step":"antigravity-gemini-subscription","model":"gemini-4-neon","effort":"low"}"#,
        )
        .unwrap();
        let raw_tokens = (u * 1e6 / weight).round();
        std::fs::write(
            sessions.join(format!("{name}.tokens")),
            format!("{raw_tokens}\n"),
        )
        .unwrap();
        let began = SessionLog::began_of(name).unwrap().as_second();
        t0 = t0.min(began);
        let ended = Timestamp::from_second(began + dur).unwrap();
        let file = std::fs::File::options().write(true).open(&answer).unwrap();
        file.set_modified(ended.into()).unwrap();
        rec.insert(
            id.into(),
            ItemCost {
                source: agy.word().into(),
                size: "S".into(),
                kind: "bug".into(),
                shipped: ended.to_string(),
                estimate_units: Some(u),
                real_units: Some(u),
                real_quota_pct: Some(0.0),
                quota_version: 1,
                sessions: vec![name.into()],
                ..ItemCost::default()
            },
        );
    }
    save(&tools, &rec);

    let history = vec![
        agy_reading(t0 - 60, 69.0, "2026-12-17"),
        agy_reading(t0 + 90, 69.0, "2026-12-17"),
        agy_reading(t0 + 210, 69.0, "2026-12-17"),
        agy_reading(t0 + 360, 68.0, "2026-12-17"),
    ];
    std::fs::write(
        state.join(quota::HISTORY_FILE),
        serde_json::to_string(&history).unwrap(),
    )
    .unwrap();

    let mut rec = Arc::new(rec);
    backfill_quota_now(&mut Kept::default(), &tools, &mut rec);
    let _ = std::fs::remove_dir_all(&dir);

    assert_eq!(rec["b1"].real_quota_pct, Some(0.2));
    assert_eq!(rec["b2"].real_quota_pct, Some(0.3));
    assert_eq!(rec["b3"].real_quota_pct, Some(0.5));
    assert_eq!(rec["b1"].estimate_quota_pct, Some(0.2));
    assert_eq!(rec["b2"].estimate_quota_pct, Some(0.3));
    assert_eq!(rec["b3"].estimate_quota_pct, Some(0.5));

    let hist = history_for(&rec, agy, None);
    assert_eq!(hist.unit, CostUnit::QuotaPct);
    assert_eq!(hist.rows.len(), 3);
    assert!(hist.rows.iter().all(|r| r.real.is_some()));
    assert_eq!(hist.rows[0].real, Some(0.2));
    assert_eq!(hist.rows[1].real, Some(0.3));
    assert_eq!(hist.rows[2].real, Some(0.5));
}

#[test]
fn pool_unit_ignores_downward_api_jitter_and_resets() {
    let history = vec![
        agy_reading(1000, 69.0, "2026-12-10"),
        agy_reading(1100, 67.0, "2026-12-10"),
        agy_reading(1200, 69.0, "2026-12-10"),
        agy_reading(1300, 68.0, "2026-12-10"),
        agy_reading(2000, 100.0, "2026-12-17"),
        agy_reading(2300, 98.0, "2026-12-17"),
    ];
    let spans = vec![
        quota::WeightedSpan {
            began: 1010,
            ended: 1090,
            weight: 0.2,
        },
        quota::WeightedSpan {
            began: 1110,
            ended: 1190,
            weight: 0.3,
        },
        quota::WeightedSpan {
            began: 1210,
            ended: 1290,
            weight: 0.5,
        },
        quota::WeightedSpan {
            began: 2050,
            ended: 2250,
            weight: 2.0,
        },
    ];
    let unit = quota::pool_unit(&history, Pool::Gemini, &spans);
    assert_eq!(unit.map(|u| Prices::round(u, 4)), Some(1.0));
}
