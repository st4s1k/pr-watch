// What the cards say, picked from the read (`run-queue.sh progress --json`, the terminal board's own read): a lane
// gathered from its parts, and the small getters every card uses.
use serde_json::Value;

pub fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or("")
}

pub fn count(v: &Value, key: &str) -> i64 {
    v[key].as_i64().unwrap_or(0)
}

pub fn num(v: &Value, key: &str) -> f64 {
    v[key].as_f64().unwrap_or(0.0)
}

pub fn list(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or(&[])
}

/// A path of [x, y] points, as the read's series and the chart's numbers give them
pub fn points(v: &Value) -> Vec<[f64; 2]> {
    list(v)
        .iter()
        .filter_map(|p| Some([p[0].as_f64()?, p[1].as_f64()?]))
        .collect()
}

/// [x, y] when the read gives one
pub fn point(v: &Value) -> Option<[f64; 2]> {
    Some([v[0].as_f64()?, v[1].as_f64()?])
}

/// One lane: its key, its heading's key and its name, its runner, what it builds or ships, its queue, its parked and
/// its done
pub struct Lane<'a> {
    pub key: &'static str,
    pub title: &'static str,
    pub name: &'static str,
    pub runner: &'a Value,
    pub flight: &'a Value,
    pub ship: &'a Value,
    pub queue: &'a Value,
    pub parked: &'a [Value],
    pub done: &'a [Value],
}

/// The five lanes in the board's order. The features runner keeps its parts at the read's top; the tools lane keeps
/// its own done list
pub fn lanes(r: &Value) -> Vec<Lane<'_>> {
    let lane = |key, title, name, part: &'static str| {
        let own = if key == "queue" { r } else { &r[part] };
        let done = if key == "tools" {
            &own["done"]
        } else {
            &r["done"][key]
        };
        Lane {
            key,
            title,
            name,
            runner: &own["runner"],
            flight: &own["flight"],
            ship: &own["ship"],
            queue: &own["queue"],
            parked: list(&r["parked"][key]),
            done: list(done),
        }
    };
    vec![
        lane("queue", "FEATURES", "Features", ""),
        lane("bugs", "BUGS", "Bugs", "bugs"),
        lane("testfix", "TESTS", "Tests", "testfix"),
        lane("tools", "TOOLS", "Tools", "tools"),
        lane("rust", "RUST", "Rust", "rust"),
    ]
}

/// When a paused lane's builds go on ("07:26"), or "" while it is not paused
pub fn goes_on<'a>(lane: &Lane<'a>) -> &'a str {
    text(&lane.runner["paused"], "until")
}

/// A runner's Claude session, its pid and label, when one runs: the one whose lane is the runner's (the features
/// runner's has none)
pub fn runner_session(r: &Value, lane: &str) -> Option<(String, String)> {
    let own = if lane == "queue" { "" } else { lane };
    list(&r["sessions"]["runner"])
        .iter()
        .find(|s| text(s, "lane") == own)
        .map(|s| (text(s, "pid").to_string(), text(s, "label").to_string()))
}

/// A lane's folder in dev/queue (the features lane's is app, the tests lane's tests)
pub fn folder(lane: &str) -> &str {
    match lane {
        "queue" => "app",
        "testfix" => "tests",
        other => other,
    }
}
