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
        let word = |i: usize| args.get(i).map(String::as_str).unwrap_or("");
        let lane = word(1);
        match word(0) {
            "lane-mark" if word(2) == "doneSeen" && LANES.contains(&lane) => {
                if let Some(done) = read.pointer_mut(&format!("/done/{lane}")) {
                    *done = json!({"Ok": []});
                }
            }
            "pause" if args.len() == 1 => Self::hold(read, |h| {
                h.pause = Some(Pause {
                    by: By::You,
                    since: Ok(now_hm()),
                    waiting_for: vec![],
                })
            }),
            "resume" if args.len() == 1 => Self::hold(read, |h| h.pause = None),
            "pause" if LANES.contains(&lane) => Self::hold(read, |h| {
                h.lanes.insert(lane.to_string(), Ok(now_hm()));
            }),
            "resume" if LANES.contains(&lane) => Self::hold(read, |h| {
                if let Some(since) = h
                    .pause
                    .as_ref()
                    .filter(|p| p.by == By::You)
                    .map(|p| p.since.clone())
                {
                    h.pause = None;
                    for other in LANES.iter().filter(|l| **l != lane) {
                        h.lanes
                            .entry(other.to_string())
                            .or_insert_with(|| since.clone());
                    }
                }
                h.lanes.remove(lane);
            }),
            "pause-at" if LANES.contains(&lane) => Self::hold(read, |h| match args.get(2) {
                Some(title) => {
                    h.here.insert(lane.to_string(), title.clone());
                }
                None => {
                    h.here.remove(lane);
                }
            }),
            "vip" | "unvip" if LANES.contains(&lane) => {
                let on = word(0) == "vip";
                Self::rows(read, lane, |q| {
                    q.rows
                        .iter_mut()
                        .filter(|x| x.title == word(2))
                        .for_each(|x| {
                            x.priority = if on { Priority::High } else { Priority::Medium }
                        })
                });
            }
            "vip-move" if LANES.contains(&lane) => Self::rows(read, lane, |q| {
                let marked: Vec<usize> = (0..q.rows.len())
                    .filter(|&i| {
                        q.rows[i].priority.goes_first() && q.rows[i].lifted_by.is_none() && !q.rows[i].building
                    })
                    .collect();
                let at = marked.iter().position(|&i| q.rows[i].title == word(2));
                let other = at
                    .and_then(|at| {
                        if word(3) == "up" {
                            at.checked_sub(1)
                        } else {
                            Some(at + 1)
                        }
                    })
                    .and_then(|n| marked.get(n));
                if let (Some(at), Some(&other)) = (at, other) {
                    q.rows.swap(marked[at], other);
                }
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
                    for (key, value) in keys.as_object().into_iter().flatten() {
                        g.set(key, value);
                    }
                });
            }
            "groom-check" | "docsweep" if word(1) == "start" => {
                let key = if word(0) == "groom-check" {
                    "groom"
                } else {
                    "docsweep"
                };
                let mut jobs = crate::read::jobs(read);
                if let Some(j) = jobs.iter_mut().find(|j| j.key == key) {
                    j.running = true;
                    j.state = "Running".into();
                }
                read["jobs"] = json!(jobs);
            }
            _ => {}
        }
        (*read != before).then_some(before)
    }
}
