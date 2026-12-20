use jiff::tz::TimeZone;
use prw_dev::chart::Chart;
use prw_dev::reader::gateheld::GatePause;
use prw_dev::reader::gaterule::Mode;
use prw_dev::reader::usage::Usage;
use serde_json::{json, Value};

fn differs(path: &str, got: &Value, want: &Value, tol: f64) -> Option<String> {
    match (got, want) {
        (Value::Number(a), Value::Number(b)) => {
            let (a, b) = (a.as_f64()?, b.as_f64()?);
            ((a - b).abs() > tol * b.abs().max(1.0)).then(|| format!("{path}: {a} is not {b}"))
        }
        (Value::Array(a), Value::Array(b)) => {
            if a.len() != b.len() {
                return Some(format!("{path}: {} items, not {}", a.len(), b.len()));
            }
            a.iter()
                .zip(b)
                .enumerate()
                .find_map(|(i, (x, y))| differs(&format!("{path}[{i}]"), x, y, tol))
        }
        (Value::Object(a), Value::Object(b)) => {
            if a.keys().ne(b.keys()) {
                let keys =
                    |m: &serde_json::Map<String, Value>| m.keys().cloned().collect::<Vec<_>>();
                return Some(format!("{path}: keys {:?}, not {:?}", keys(a), keys(b)));
            }
            a.iter()
                .find_map(|(k, x)| differs(&format!("{path}.{k}"), x, &b[k], tol))
        }
        _ => (got != want).then(|| format!("{path}: {got} is not {want}")),
    }
}

#[test]
fn the_chart_s_numbers_agree_with_the_typescript_model() {
    let cases: Vec<Value> = serde_json::from_str(include_str!("../fixtures/agree.json")).unwrap();
    assert_eq!(cases.len(), 3);
    let tz = TimeZone::get("Europe/Athens").expect("the zone");
    for case in cases {
        let name = case["name"].as_str().unwrap();
        let mut read: Value = serde_json::from_str(include_str!("../fixtures/usage.json")).unwrap();
        let mut usage: Usage = serde_json::from_value(read["usage"].clone()).unwrap();
        for (k, v) in case["usage"].as_object().unwrap() {
            let (text, number, switch) = (v.as_str(), v.as_f64(), v.as_bool());
            match k.as_str() {
                "gate_mode" => usage.gate.mode = Mode::of(text.unwrap()).unwrap(),
                "gate_keep" => usage.keep = number,
                "gate_resume" => usage.gate.resume = switch.unwrap(),
                "gate_held" => usage.held = switch.unwrap().then(GatePause::default),
                "gate_points" => usage.gate.points = number.unwrap(),
                other => panic!("{name}: no field for {other}"),
            }
        }
        read["usage"] = json!(usage);
        Chart::fill_in(&mut read, &tz);
        let mut chart = read["usage"]["chart"].clone();
        for day in chart["days"].as_array_mut().into_iter().flatten() {
            for key in ["calendar_up", "pause", "go_on", "floor", "extra"] {
                day.as_object_mut().map(|d| d.remove(key));
            }
        }
        let mut want = case.clone();
        for day in chart["days"]
            .as_array_mut()
            .into_iter()
            .flatten()
            .chain(want["days"].as_array_mut().into_iter().flatten())
        {
            if let Some(d) = day.as_object_mut() {
                d.remove("who");
                d.remove("builds");
                d.remove("start");
            }
        }
        for (key, tol) in [("room", 1e-9), ("steps", 1e-9), ("days", 1e-3)] {
            if let Some(why) = differs(&format!("{name} {key}"), &chart[key], &want[key], tol) {
                panic!("{why}");
            }
        }
    }
}
