// The chart's numbers the window makes (src/chart.rs) agree with the terminal board's model (keepsteps.ts, budget.ts):
// eight saved reads, made by `fixtures/agree.mjs`, within 0.1 %.
use board_window::chart::fill_in;
use jiff::tz::TimeZone;
use serde_json::Value;

/// Where `got` and `want` differ, with the path to it; none when they agree
fn differs(path: &str, got: &Value, want: &Value) -> Option<String> {
    match (got, want) {
        (Value::Number(a), Value::Number(b)) => {
            let (a, b) = (a.as_f64()?, b.as_f64()?);
            ((a - b).abs() > 1e-3 * b.abs().max(1.0)).then(|| format!("{path}: {a} is not {b}"))
        }
        (Value::Array(a), Value::Array(b)) => {
            if a.len() != b.len() {
                return Some(format!("{path}: {} items, not {}", a.len(), b.len()));
            }
            a.iter()
                .zip(b)
                .enumerate()
                .find_map(|(i, (x, y))| differs(&format!("{path}[{i}]"), x, y))
        }
        (Value::Object(a), Value::Object(b)) => {
            if a.keys().ne(b.keys()) {
                let keys =
                    |m: &serde_json::Map<String, Value>| m.keys().cloned().collect::<Vec<_>>();
                return Some(format!("{path}: keys {:?}, not {:?}", keys(a), keys(b)));
            }
            a.iter()
                .find_map(|(k, x)| differs(&format!("{path}.{k}"), x, &b[k]))
        }
        _ => (got != want).then(|| format!("{path}: {got} is not {want}")),
    }
}

#[test]
fn the_chart_s_numbers_agree_with_the_typescript_model() {
    let cases: Vec<Value> = serde_json::from_str(include_str!("../fixtures/agree.json")).unwrap();
    assert_eq!(cases.len(), 8);
    let tz = TimeZone::get("Europe/Chisinau").expect("the zone");
    for case in cases {
        let name = case["name"].as_str().unwrap();
        let mut read: Value = serde_json::from_str(include_str!("../fixtures/read.json")).unwrap();
        for (k, v) in case["usage"].as_object().unwrap() {
            read["usage"][k] = v.clone();
        }
        read["usage"]["chart"] = serde_json::json!({ "room": case["room"] });
        fill_in(&mut read, &tz);
        let chart = &read["usage"]["chart"];
        for key in ["steps", "plan"] {
            if let Some(why) = differs(&format!("{name} {key}"), &chart[key], &case[key]) {
                panic!("{why}");
            }
        }
    }
}
