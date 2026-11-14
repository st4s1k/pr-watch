use super::*;

// Thu 12 Nov's shape: the week climbs, falls (a reset), climbs on; the builds fall with it
fn series() -> WeekSeries {
    WeekSeries {
        points: vec![[0.0, 30.0], [6.0, 40.0], [8.0, 5.0], [16.0, 10.0], [24.0, 20.0]],
        builds: vec![[0.0, 10.0], [6.0, 14.0], [8.0, 4.0], [24.0, 8.0]],
        prwatch: vec![[0.0, 1.0], [24.0, 2.0]],
        ..Default::default()
    }
}

fn num(v: &Value, k: &str) -> f64 {
    v[k].as_f64().unwrap()
}

#[test]
fn a_day_with_falls_counts_its_climbs() {
    let d = day_who(&series(), 0.0, 24.0);
    let t = &d["total"];
    assert!(num(t, "all") > 0.0);
    assert!((num(t, "all") - (num(t, "builds") + num(t, "prwatch") + num(t, "sessions"))).abs() < 1e-9);
    assert!(d["hours"].as_array().unwrap().iter().all(|h| num(h, "all") >= 0.0 && num(h, "sessions") >= 0.0));
    // the climbs: 10 + 5 + 10 in all, 8 of them the builds', 1 PR Watch's
    assert!((num(t, "all") - 25.0).abs() < 1e-9, "{t}");
    assert!((num(t, "builds") - 8.0).abs() < 1e-9 && (num(t, "sessions") - 16.0).abs() < 1e-9, "{t}");
}

#[test]
fn the_reset_row_is_the_sum_of_the_drops() {
    let d = day_who(&series(), 0.0, 24.0);
    assert!((num(&d, "gave_back") - 35.0).abs() < 1e-9, "{d}");
}

#[test]
fn a_day_with_no_fall_reads_its_levels_and_has_no_reset_row() {
    let s = WeekSeries {
        points: vec![[0.0, 30.0], [24.0, 45.0]],
        builds: vec![[0.0, 1.0], [24.0, 4.0]],
        prwatch: vec![[0.0, 0.0], [24.0, 2.0]],
        ..Default::default()
    };
    let d = day_who(&s, 0.0, 24.0);
    assert!((num(&d["total"], "all") - 15.0).abs() < 1e-9);
    assert!((num(&d["total"], "builds") - 3.0).abs() < 1e-9);
    assert!(d["gave_back"].is_null());
}
