use crate::queue::priority::{Setter, GROOM, MAINTAINER};
use crate::read::{errors, holds, queue, usage};
use crate::reader::gaterule::Gate;
use crate::reader::holds::{now_hm, By, Holds, Pause};
use crate::reader::items::{Listed, Priority};
use crate::reader::queue::QueueRow;
use crate::rowstate::LANES;
use serde_json::{json, Value};

pub struct Press;

impl Press {
    fn hold(read: &mut Value, change: impl FnOnce(&mut Holds)) {
        let mut held = holds(read);
        change(&mut held);
        read["holds"] = json!(held);
    }

    fn drop_rows(read: &mut Value, path: &str, gone: impl Fn(&Value) -> bool) {
        if let Some(list) = read.pointer_mut(path).and_then(Value::as_array_mut) {
            list.retain(|x| !gone(x));
        }
    }

    fn rows(read: &mut Value, lane: &str, change: impl FnOnce(&mut Listed<QueueRow>)) {
        let before = queue(read, lane);
        let mut now = before.clone();
        change(&mut now);
        if now != before {
            read["queues"][lane] = json!(now);
        }
    }

    fn moved(q: &mut Listed<QueueRow>, id: &str, side: &str, other: &str) {
        let Some(at) = q.rows.iter().position(|x| x.id == id) else {
            return;
        };
        let row = q.rows.remove(at);
        let to = q.rows.iter().position(|x| x.id == other);
        let to = to.map_or(at, |n| n + usize::from(side == "after"));
        q.rows.insert(to, row);
    }

    fn gate(read: &mut Value, change: impl FnOnce(&mut Gate)) {
        let mut u = usage(read);
        let before = u.gate.clone();
        change(&mut u.gate);
        if u.gate != before {
            read["usage"] = json!(u);
        }
    }

    pub fn apply(read: &mut Value, args: &[String]) -> Option<Value> {
        let before = read.clone();
        let word = |i: usize| args.get(i).map_or("", String::as_str);
        let lane = word(1);
        match word(0) {
            "lane-mark" if word(2) == "doneSeen" && LANES.contains(&lane) => {
                if let Some(done) = read.pointer_mut(&format!("/done/{lane}")) {
                    *done = json!({"Ok": []});
                }
            }
            "pause" if args.len() == 1 || lane == "all" => Self::hold(read, |h| {
                let why = if lane == "all" { word(2) } else { "" };
                h.pause = Some(Pause {
                    by: By::You,
                    since: Ok(now_hm()),
                    waiting_for: vec![],
                    why: why.to_string(),
                });
            }),
            "resume" if args.len() == 1 => Self::hold(read, |h| h.pause = None),
            "pause" if LANES.contains(&lane) => Self::hold(read, |h| {
                h.lanes.insert(lane.to_string(), Ok(now_hm()));
                let why = word(2);
                if why.is_empty() {
                    h.lane_why.remove(lane);
                } else {
                    h.lane_why.insert(lane.to_string(), why.to_string());
                }
            }),
            "resume" if LANES.contains(&lane) => Self::hold(read, |h| {
                if let Some((since, why)) = h
                    .pause
                    .as_ref()
                    .filter(|p| p.by != By::Network)
                    .map(|p| (p.since.clone(), p.why.clone()))
                {
                    h.pause = None;
                    for other in LANES.iter().filter(|l| **l != lane) {
                        let added = !h.lanes.contains_key(*other);
                        h.lanes
                            .entry(other.to_string())
                            .or_insert_with(|| since.clone());
                        if added && !why.is_empty() {
                            h.lane_why.insert(other.to_string(), why.clone());
                        }
                    }
                }
                h.lanes.remove(lane);
                h.lane_why.remove(lane);
            }),
            "pause-at" if LANES.contains(&lane) => Self::hold(read, |h| {
                if let Some(title) = args.get(2) {
                    h.here.insert(lane.to_string(), title.clone());
                    let why = word(3);
                    if why.is_empty() {
                        h.here_why.remove(lane);
                    } else {
                        h.here_why.insert(lane.to_string(), why.to_string());
                    }
                } else {
                    h.here.remove(lane);
                    h.here_why.remove(lane);
                }
            }),
            "stop-all" if lane == "after" => Self::hold(read, |h| {
                let why = word(2);
                for l in LANES {
                    h.stops.insert(l.to_string(), why.to_string());
                    if !h.stop_by_you.iter().any(|k| k == l) {
                        h.stop_by_you.push(l.to_string());
                    }
                }
            }),
            "priority" if LANES.contains(&lane) => {
                let want = word(3);
                if want == GROOM {
                    Self::rows(read, lane, |q| {
                        q.rows
                            .iter_mut()
                            .filter(|x| {
                                x.title == word(2)
                                    && x.priority != Priority::Urgent
                                    && Setter::holds(x.priority_by.as_deref())
                            })
                            .for_each(|x| x.priority_by = Some(GROOM.to_string()));
                    });
                } else if let Some(level) = Priority::of_word(want) {
                    Self::rows(read, lane, |q| {
                        q.rows
                            .iter_mut()
                            .filter(|x| x.title == word(2))
                            .for_each(|x| {
                                x.priority = level;
                                x.priority_by = Some(MAINTAINER.to_string());
                            });
                    });
                }
            }
            "priority-move" if LANES.contains(&lane) => Self::rows(read, lane, |q| {
                Self::moved(q, word(2), word(3), word(4));
            }),
            "park" | "queuedir" if word(0) == "park" || word(1) == "park" => {
                for l in LANES {
                    Self::rows(read, l, |q| q.rows.retain(|x| x.title != word(3)));
                }
            }
            "errorwatch" if word(1) == "--clear-shown" => {
                if let Ok(mut now) = errors(read) {
                    now.clear(&args[2..], &jiff::Zoned::now());
                    read["errors"] = json!(Ok::<_, String>(now));
                }
            }
            "unpark" => {
                for l in LANES {
                    Self::drop_rows(read, &format!("/parked/{l}/rows"), |x| {
                        x["title"] == word(2)
                    });
                }
            }
            "queuedir" if word(1) == "queue-it" => {
                for l in LANES {
                    Self::drop_rows(read, &format!("/later/{l}/rows"), |x| x["id"] == word(3));
                }
            }
            "gate-set" => {
                let keys: Value = serde_json::from_str(word(1)).unwrap_or_default();
                Self::gate(read, |g| {
                    let obj = keys.as_object();
                    let clearing =
                        obj.and_then(|o| o.get("spend")).and_then(Value::as_f64) == Some(0.0);
                    let replacing = obj
                        .and_then(|o| o.get("spend"))
                        .and_then(Value::as_f64)
                        .is_some_and(|n| n > 0.0)
                        && obj.is_some_and(|o| !o.contains_key("spend_end"));
                    for (key, value) in obj.into_iter().flatten() {
                        g.set(key, value);
                    }
                    if clearing {
                        g.spend_until.clear();
                        g.spend_at = None;
                        g.spend_end = None;
                    } else if replacing {
                        g.spend_end = None;
                    }
                });
            }
            "groom-check" | "docsweep" | "dig" | "optimizer" if word(1) == "start" => {
                let key = match word(0) {
                    "groom-check" => "groom",
                    "dig" => "dig",
                    "optimizer" => "optimizer",
                    _ if word(2) == "--full" => "docsfull",
                    _ => "docsweep",
                };
                let mut jobs = crate::read::jobs(read);
                if let Some(j) = jobs.iter_mut().find(|j| j.key == key) {
                    j.running = true;
                    j.state = "Running".into();
                }
                read["jobs"] = json!(jobs);
            }
            "set-setting"
                if word(2) == "workers" && crate::cmds::setsetting::RUNNERS.contains(&lane) =>
            {
                if let Some(n) = word(3).parse::<u32>().ok().filter(|n| *n >= 1) {
                    let key = if lane == "runner" { "" } else { lane };
                    let mut s = crate::read::settings(read);
                    let before_n = s.lanes.get(key).map_or(1, |l| l.workers);
                    if before_n != n {
                        s.lanes
                            .entry(key.to_string())
                            .or_insert_with(|| {
                                crate::reader::settings::lane(&serde_json::Map::new(), key)
                            })
                            .workers = n;
                        read["settings"] = json!(s);
                    }
                }
            }
            _ => {}
        }
        (*read != before).then_some(before)
    }
}
