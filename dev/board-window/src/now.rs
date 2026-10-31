// What a press shows at once (the maintainer, 2026-10-29: "shouldn't the queue be loaded in-memory for fast operations?"):
// the window changes its own copy of the read as the press is made; the next read replaces it with the real state.
use crate::read::{holds, queue};
use crate::reader::holds::{now_hm, By, Holds, Pause};
use crate::reader::items::Listed;
use crate::reader::queue::QueueRow;
use crate::rowstate::LANES;
use serde_json::{json, Value};

/// Changes the holds in `read` (reader/holds.rs) and writes them back
fn hold(read: &mut Value, change: impl FnOnce(&mut Holds)) {
    let mut held = holds(read);
    change(&mut held);
    read["holds"] = json!(held);
}

/// Drops from the list at `path` (a JSON pointer, when the read has one) the rows that `gone` says
fn drop_rows(read: &mut Value, path: &str, gone: impl Fn(&Value) -> bool) {
    if let Some(list) = read.pointer_mut(path).and_then(Value::as_array_mut) {
        list.retain(|x| !gone(x));
    }
}

/// Changes a lane's typed Queue rows (reader/queue.rs) in `read`, as `hold` changes the holds
fn rows(read: &mut Value, lane: &str, change: impl FnOnce(&mut Listed<QueueRow>)) {
    let before = queue(read, lane);
    let mut now = before.clone();
    change(&mut now);
    if now != before {
        read["queues"][lane] = json!(now);
    }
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
            if let Some(done) = read.pointer_mut(&format!("/done/{lane}")) {
                *done = json!({"Ok": []}); // read, and nothing new
            }
        }
        "pause" if args.len() == 1 => hold(read, |h| {
            h.pause = Some(Pause { by: By::You, since: Ok(now_hm()), waiting_for: vec![] })
        }),
        "resume" if args.len() == 1 => hold(read, |h| h.pause = None),
        "pause" if LANES.contains(&lane) => hold(read, |h| {
            h.lanes.insert(lane.to_string(), Ok(now_hm()));
        }),
        "resume" if LANES.contains(&lane) => hold(read, |h| {
            // the 2026-10-27 rule: the top Pause ends and the other runners are paused on their own
            if let Some(since) = h.pause.as_ref().filter(|p| p.by == By::You).map(|p| p.since.clone()) {
                h.pause = None;
                for other in LANES.iter().filter(|l| **l != lane) {
                    h.lanes.entry(other.to_string()).or_insert_with(|| since.clone()); // its own time wins
                }
            }
            h.lanes.remove(lane);
        }),
        "pause-at" if LANES.contains(&lane) => hold(read, |h| match args.get(2) {
            Some(title) => {
                h.here.insert(lane.to_string(), title.clone());
            }
            None => {
                h.here.remove(lane);
            }
        }),
        "vip" | "unvip" if LANES.contains(&lane) => {
            let on = word(0) == "vip";
            rows(read, lane, |q| q.rows.iter_mut().filter(|x| x.title == word(2)).for_each(|x| x.vip = on));
        }
        "queuedir" if word(1) == "park" || word(1) == "parkinbox" => {
            let title = if word(1) == "park" { word(3) } else { word(2) };
            for l in LANES {
                rows(read, l, |q| q.rows.retain(|x| x.title != title));
            }
        }
        "errorwatch" if word(1) == "--clear-shown" => {
            drop_rows(read, "/errors", |x| args[2..].iter().any(|id| x["id"] == id.as_str()));
        }
        "unpark" => {
            for l in LANES {
                drop_rows(read, &format!("/parked/{l}/rows"), |x| x["title"] == word(2));
            }
        }
        "queuedir" if word(1) == "queue-it" => {
            for l in LANES {
                drop_rows(read, &format!("/later/{l}/rows"), |x| x["id"] == word(3));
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
