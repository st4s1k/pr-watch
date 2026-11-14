use super::*;
use serde_json::json;

// Thu 12 Nov: two resets; the builds' line falls with them, the builds' use as a level too
fn thu_12_nov() -> Value {
    json!({
        "who": { "total": { "builds": 42.9 } },
        "builds": {
            "line": [[[0.0, 0.0], [3.03, 8.0], [3.03, -12.0], [11.03, -2.0], [11.03, -15.0], [24.0, -10.8]]],
            "used": [[0.0, 0.0], [3.03, 11.0], [3.03, -24.0], [24.0, -13.4]],
        },
    })
}

#[test]
fn a_reset_day_compares_the_builds_climbs_with_their_lines_climbs() {
    let (spent, own) = builds_against_line(&thu_12_nov()).unwrap();
    assert!((spent - 42.9).abs() < 1e-9, "{spent}");
    // the line's rises: 8 + 10 + 4.2, its falls left out
    assert!((own - 22.2).abs() < 1e-9, "{own}");
}
