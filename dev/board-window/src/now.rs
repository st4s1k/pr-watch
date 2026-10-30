// What a press shows at once (the maintainer, 2026-10-29: "shouldn't the queue be loaded in-memory for fast operations?"):
// the window changes its own copy of the read as the press is made; the next read replaces it with the real state.
use serde_json::{json, Value};

const LANES: [&str; 5] = ["queue", "bugs", "testfix", "tools", "rust"];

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
        "pause" if args.len() == 1 => read["pause"] = json!({"by": "you"}),
        "resume" if args.len() == 1 => read["pause"] = Value::Null,
        "pause" if LANES.contains(&lane) => {
            if let Some(held) = read["lane_pauses"].as_object_mut() {
                held.insert(lane.into(), json!("you"));
            }
        }
        "resume" if LANES.contains(&lane) => {
            if let Some(held) = read["lane_pauses"].as_object_mut() {
                held.remove(lane);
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
        _ => {}
    }
    (*read != before).then_some(before)
}
