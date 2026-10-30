// What a press shows at once (the maintainer, 2026-10-29: "shouldn't the queue be loaded in-memory for fast operations?"):
// the window changes its own copy of the read as the press is made; the next read replaces it with the real state.
use crate::reader::holds::now_hm;
use crate::rowstate::{top_paused, LANES};
use serde_json::{json, Value};

/// Drops from the list at `path` (a JSON pointer, when the read has one) the rows that `gone` says
fn drop_rows(read: &mut Value, path: &str, gone: impl Fn(&Value) -> bool) {
    if let Some(list) = read.pointer_mut(path).and_then(Value::as_array_mut) {
        list.retain(|x| !gone(x));
    }
}

/// A lane's queue rows: the features lane's are the read's own
fn queue_of(lane: &str) -> String {
    if lane == "queue" { "/queue/next".into() } else { format!("/{lane}/queue/next") }
}

/// gate-set's keys and the usage fields of the read that show them
const FIELDS: [(&str, &str); 13] = [
    ("mode", "gate_mode"),
    ("keep_day", "gate_keep_day"),
    ("keep", "gate_keep_set"),
    ("points", "gate_points"),
    ("gap", "gate_gap"),
    ("pause_start", "gate_pause_start"),
    ("corner", "gate_corner"),
    ("budget", "gate_budget_set"),
    ("rate", "gate_rate"),
    ("start", "gate_start"),
    ("under", "gate_under"),
    ("free_day", "gate_free_day"),
    ("free_hour", "gate_free_hour"),
];

/// The usage field gate-set's `key` shows in the read
pub fn field_of(key: &str) -> Option<&'static str> {
    FIELDS.iter().find(|(k, _)| *k == key).map(|(_, f)| *f)
}

/// Changes `read` as the run-queue.sh call `args` will; the read before when something changed
pub fn apply(read: &mut Value, args: &[String]) -> Option<Value> {
    let before = read.clone();
    let word = |i: usize| args.get(i).map(String::as_str).unwrap_or("");
    let lane = word(1);
    match word(0) {
        "lane-mark" if word(2) == "doneSeen" && LANES.contains(&lane) => {
            let path = if lane == "tools" { "/tools/done".to_string() } else { format!("/done/{lane}") };
            if let Some(done) = read.pointer_mut(&path) {
                *done = json!([]);
            }
        }
        "pause" if args.len() == 1 => read["pause"] = json!({"by": "you", "since": now_hm()}),
        "resume" if args.len() == 1 => read["pause"] = Value::Null,
        "pause" if LANES.contains(&lane) => {
            if !read["lane_pauses"].is_object() {
                read["lane_pauses"] = json!({});
            }
            read["lane_pauses"][lane] = json!(now_hm());
        }
        "resume" if LANES.contains(&lane) => {
            // the 2026-10-27 rule: the top Pause ends and the other runners are paused on their own
            if top_paused(read) {
                let since = read["pause"]["since"].clone();
                if !read["lane_pauses"].is_object() {
                    read["lane_pauses"] = json!({});
                }
                for other in LANES.iter().filter(|l| **l != lane) {
                    if read["lane_pauses"][*other].as_str().unwrap_or("").is_empty() {
                        read["lane_pauses"][*other] = since.clone(); // its own time wins
                    }
                }
                read["pause"] = Value::Null;
            }
            if let Some(held) = read["lane_pauses"].as_object_mut() {
                held.remove(lane);
            }
        }
        "pause-at" if LANES.contains(&lane) => {
            if !read["pause_at"].is_object() {
                read["pause_at"] = json!({});
            }
            match args.get(2) {
                Some(title) => read["pause_at"][lane] = json!(title),
                None => {
                    read["pause_at"].as_object_mut().map(|held| held.remove(lane));
                }
            }
        }
        "vip" | "unvip" if LANES.contains(&lane) => {
            let on = word(0) == "vip";
            let rows = read.pointer_mut(&queue_of(lane)).and_then(Value::as_array_mut);
            for x in rows.into_iter().flatten().filter(|x| x["title"] == word(2)) {
                x["vip"] = json!(on);
            }
        }
        "queuedir" if word(1) == "park" || word(1) == "parkinbox" => {
            let title = if word(1) == "park" { word(3) } else { word(2) };
            for l in LANES {
                drop_rows(read, &queue_of(l), |x| x["title"] == title);
            }
        }
        "errorwatch" if word(1) == "--clear-shown" => {
            drop_rows(read, "/errors", |x| args[2..].iter().any(|id| x["id"] == id.as_str()));
        }
        "unpark" => {
            for l in LANES {
                drop_rows(read, &format!("/parked/{l}"), |x| x["title"] == word(2));
            }
        }
        "queuedir" if word(1) == "queue-it" => {
            for l in LANES {
                drop_rows(read, &format!("/later/{l}"), |x| x["id"] == word(3));
            }
        }
        "gate-set" => {
            let keys: Value = serde_json::from_str(word(1)).unwrap_or_default();
            for (key, value) in keys.as_object().into_iter().flatten() {
                if let Some(field) = field_of(key) {
                    read["usage"][field] = value.clone();
                }
            }
        }
        _ => {}
    }
    (*read != before).then_some(before)
}
