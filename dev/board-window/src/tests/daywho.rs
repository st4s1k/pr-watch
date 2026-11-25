use super::*;

// Thu 12 Nov's shape: the week climbs, falls (a reset), climbs on; the builds fall with it
fn series() -> WeekSeries {
    WeekSeries {
        points: vec![
            [0.0, 30.0],
            [6.0, 40.0],
            [8.0, 5.0],
            [16.0, 10.0],
            [24.0, 20.0],
        ],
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
    let d = day_who(&series(), 0.0, 24.0, 0.0);
    let t = &d["total"];
    assert!(num(t, "all") > 0.0);
    assert!(
        (num(t, "all") - (num(t, "builds") + num(t, "prwatch") + num(t, "sessions"))).abs() < 1e-9
    );
    assert!(d["hours"]
        .as_array()
        .unwrap()
        .iter()
        .all(|h| num(h, "all") >= 0.0 && num(h, "sessions") >= 0.0));
    // the climbs: 10 + 5 + 10 in all, 8 of them the builds', 1 PR Watch's
    assert!((num(t, "all") - 25.0).abs() < 1e-9, "{t}");
    assert!(
        (num(t, "builds") - 8.0).abs() < 1e-9 && (num(t, "sessions") - 16.0).abs() < 1e-9,
        "{t}"
    );
}

#[test]
fn the_reset_row_is_the_sum_of_the_drops() {
    let d = day_who(&series(), 0.0, 24.0, 0.0);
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
    let d = day_who(&s, 0.0, 24.0, 0.0);
    assert!((num(&d["total"], "all") - 15.0).abs() < 1e-9);
    assert!((num(&d["total"], "builds") - 3.0).abs() < 1e-9);
    assert!(d["gave_back"].is_null());
}

#[test]
fn the_bands_are_levels_that_end_at_the_line() {
    let s = series();
    // the floor of this day, the week's 0 %: the area under the line is all of it, so each band is its level
    let d = day_who(&s, 0.0, 24.0, -30.0);
    let b = &d["bands"];
    let pts = |k: &str| {
        b[k].as_array()
            .unwrap()
            .iter()
            .map(|p| (p[0].as_f64().unwrap(), p[1].as_f64().unwrap()))
            .collect::<Vec<_>>()
    };
    let (all, pw, bu) = (pts("all"), pts("prwatch"), pts("builds"));
    for i in 0..all.len() {
        let x = all[i].0;
        if i > 0 && x != all[i - 1].0 {
            assert!((all[i].1 - (crate::paths::Paths(&s.points).height_at(x) - 30.0)).abs() < 1e-9);
        }
        assert!(bu[i].1 <= pw[i].1 + 1e-9 && pw[i].1 <= all[i].1 + 1e-9);
        assert!(bu[i].1 + 30.0 >= 0.0 && pw[i].1 + 30.0 >= 0.0 && all[i].1 + 30.0 >= 0.0);
    }
    assert!((bu[0].1 + 20.0).abs() < 1e-9);
    let at8 = bu.iter().find(|p| p.0 == 8.0).unwrap();
    assert!((at8.1 + 26.0).abs() < 1e-9);
}

#[test]
fn thu_12_nov_counts_its_climbs_and_its_falls() {
    let s = WeekSeries {
        points: vec![
            [0.0, 30.0],
            [3.03, 41.0],
            [3.03, 4.0],
            [11.03, 54.0],
            [11.03, 6.0],
            [24.0, 25.9],
        ],
        builds: vec![
            [0.0, 24.1],
            [3.03, 35.1],
            [3.03, 3.4],
            [11.03, 27.6],
            [11.03, 3.1],
            [24.0, 10.6],
        ],
        prwatch: vec![
            [0.0, 0.8],
            [3.03, 0.8],
            [3.03, 0.1],
            [11.03, 2.1],
            [11.03, 0.2],
            [24.0, 0.6],
        ],
        ..Default::default()
    };
    let d = day_who(&s, 0.0, 24.0, 0.0);
    let near = |a: f64, b: f64| assert!((a - b).abs() < 1e-6, "{a} vs {b}");
    near(num(&d["total"], "all"), 80.9);
    near(num(&d["total"], "builds"), 42.7);
    near(num(&d, "gave_back"), 85.0);
    near(
        d["hours"]
            .as_array()
            .unwrap()
            .iter()
            .map(|h| num(h, "all"))
            .sum::<f64>(),
        80.9,
    );
    let all = d["bands"]["all"].as_array().unwrap();
    let has = |x: f64, y: f64| {
        all.iter().any(|p| {
            (p[0].as_f64().unwrap() - x).abs() < 1e-6 && (p[1].as_f64().unwrap() - y).abs() < 1e-6
        })
    };
    assert!(has(3.03, 11.0) && has(3.03, -26.0));
}

#[test]
fn fri_13_nov_shows_its_builds_band_above_the_floor() {
    // the day starts high: the builds' level (12 to 33.1 %) sits under the day's start (26.3 %), so as a level the band
    // is under the floor; it is shown by its share of the visible area under the line
    let s = WeekSeries {
        points: vec![[0.0, 26.3], [24.0, 50.0]],
        builds: vec![[0.0, 12.0], [24.0, 33.1]],
        prwatch: vec![[0.0, 1.0], [24.0, 2.0]],
        ..Default::default()
    };
    let d = day_who(&s, 0.0, 24.0, 0.0);
    let near = |a: f64, b: f64| assert!((a - b).abs() < 1e-9, "{a} vs {b}");
    let end = |k: &str| {
        d["bands"][k].as_array().unwrap().last().unwrap()[1]
            .as_f64()
            .unwrap()
    };
    let first = |k: &str| d["bands"][k].as_array().unwrap()[0][1].as_f64().unwrap();
    near(end("all"), 23.7);
    near(end("builds"), 23.7 * 33.1 / 50.0);
    near(end("prwatch"), 23.7 * 35.1 / 50.0);
    // at the start the line is on the floor, and the bands with it
    near(first("builds"), 0.0);
    near(first("prwatch"), 0.0);
}
