// The chart's numbers the window makes (src/chart.rs) agree with the terminal board's model (dayroom.ts, keepsteps.ts,
// budget.ts, dayview.ts): nine saved reads, within a billionth. A golden test on fixtures/agree.json, which stays as the
// terminal board's model made it (the TypeScript and fixtures/agree.mjs that made it are gone, the read in Rust, part 12): each
// case is the typed usage of fixtures/usage.json with the case's gate settings set.
use jiff::tz::TimeZone;
use prw_dev::chart::Chart;
use prw_dev::reader::gateheld::GatePause;
use prw_dev::reader::gaterule::Mode;
use prw_dev::reader::usage::Usage;
use serde_json::{json, Value};

/// Where `got` and `want` differ, with the path to it; none when they agree
fn differs(path: &str, got: &Value, want: &Value) -> Option<String> {
    match (got, want) {
        (Value::Number(a), Value::Number(b)) => {
            let (a, b) = (a.as_f64()?, b.as_f64()?);
            ((a - b).abs() > 1e-9 * b.abs().max(1.0)).then(|| format!("{path}: {a} is not {b}"))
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
    assert_eq!(cases.len(), 9);
    let tz = TimeZone::get("Europe/Chisinau").expect("the zone");
    for case in cases {
        let name = case["name"].as_str().unwrap();
        let mut read: Value = serde_json::from_str(include_str!("../fixtures/usage.json")).unwrap();
        let mut usage: Usage = serde_json::from_value(read["usage"].clone()).unwrap();
        for (k, v) in case["usage"].as_object().unwrap() {
            let (text, number, switch) = (v.as_str(), v.as_f64(), v.as_bool());
            match k.as_str() {
                "gate_mode" => usage.gate.mode = Mode::of(text.unwrap()).unwrap(),
                "gate_keep" => usage.keep = number,
                "gate_budget" => usage.gate.budget = number.unwrap(),
                "gate_resume" => usage.gate.resume = switch.unwrap(),
                "gate_held" => usage.held = switch.unwrap().then(GatePause::default),
                "gate_points" => usage.gate.points = number.unwrap(),
                other => panic!("{name}: no field for {other}"),
            }
        }
        read["usage"] = json!(usage);
        Chart::fill_in(&mut read, &tz);
        let mut chart = read["usage"]["chart"].clone();
        // Made after the terminal board's model, so not in its saved reads; tests/usagecalendar.rs and chartlimits.rs check them
        for day in chart["days"].as_array_mut().into_iter().flatten() {
            for key in ["calendar_up", "pause", "go_on", "floor", "extra"] {
                day.as_object_mut().map(|d| d.remove(key));
            }
        }
        // A day's use now counts its climbs, so "who" differs from the terminal board's saved reads; src/daywho.rs's own tests check it
        let mut want = case.clone();
        for day in chart["days"]
            .as_array_mut()
            .into_iter()
            .flatten()
            .chain(want["days"].as_array_mut().into_iter().flatten())
        {
            day.as_object_mut().map(|d| d.remove("who"));
        }
        for key in ["room", "steps", "plan", "days"] {
            if let Some(why) = differs(&format!("{name} {key}"), &chart[key], &want[key]) {
                panic!("{why}");
            }
        }
    }
}
