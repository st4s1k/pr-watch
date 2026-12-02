use super::*;
use crate::reader::buildcosts::Built;
use crate::reader::items::Item;
use serde_json::json;

fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

fn item(id: &str, size: &str) -> Item {
    serde_json::from_value(json!({
        "id": id, "title": id, "size": size, "kind": "behaviour", "lane": "tools", "content": [],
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
    assert_eq!(estimate(&rec, &[], "M", "behaviour", ("", "")), Some(7.5));
}

#[test]
fn fewer_than_10_use_what_there_is() {
    let rec = with(vec![
        ("a".into(), shipped("M", "behaviour", 1, Some(2.0), 1.0)),
        ("b".into(), shipped("M", "behaviour", 2, Some(4.0), 1.0)),
        ("c".into(), shipped("M", "behaviour", 3, Some(9.0), 1.0)),
    ]);
    assert_eq!(estimate(&rec, &[], "M", "behaviour", ("", "")), Some(4.0));
}

#[test]
fn falls_back_size_kind_then_size_then_all_then_build_only() {
    let rec = with(vec![
        ("a".into(), shipped("M", "bug", 1, Some(2.0), 1.0)),
        ("b".into(), shipped("M", "behaviour", 2, Some(6.0), 1.0)),
        ("c".into(), shipped("L", "bug", 3, Some(30.0), 1.0)),
    ]);
    assert_eq!(estimate(&rec, &[], "M", "bug", ("", "")), Some(2.0));
    assert_eq!(estimate(&rec, &[], "M", "feature", ("", "")), Some(4.0));
    assert_eq!(estimate(&rec, &[], "XL", "bug", ("", "")), Some(6.0));
    let built = [Built {
        units: 3.0,
        size: "S".into(),
        kind: "bug".into(),
        ..Built::default()
    }];
    assert_eq!(
        estimate(&Costs::new(), &built, "S", "bug", ("", "")),
        Some(3.0)
    );
    assert_eq!(estimate(&Costs::new(), &[], "S", "bug", ("", "")), None);
}

#[test]
fn the_table_leaves_out_an_item_shipped_15_days_ago_and_a_size_with_none_shows_dash() {
    let rec = with(vec![
        ("new".into(), shipped("M", "bug", 16, Some(20.0), 1.5)),
        ("old".into(), shipped("M", "bug", 1, Some(90.0), 9.0)),
    ]);
    let rows = table(&rec, at("2026-12-16T09:00:00Z"));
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
                    let mut kept = Kept::default();
                    let mut rec = read(&mut kept, &tools);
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
    assert_eq!(table(&Costs::new(), now), vec![]);
    let started = with(vec![("a".into(), ItemCost::default())]);
    assert_eq!(table(&started, now), vec![]);
}

#[test]
fn one_shipped_item_on_record_brings_the_table_even_when_older_than_two_weeks() {
    let rec = with(vec![(
        "old".into(),
        shipped("M", "bug", 1, Some(90.0), 9.0),
    )]);
    let rows = table(&rec, at("2026-12-31T09:00:00Z"));
    assert_eq!(rows.len(), 4);
    assert!(rows.iter().all(|r| r.items == 0));
}
