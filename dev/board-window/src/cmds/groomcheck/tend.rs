use super::stuck;
use super::world::{load, Entry, Place, World};
use crate::cmds::devhome::DevHome;
use crate::cmds::files::say;
use crate::program::Program;
use crate::queue::priority::Setter;
use crate::reader::hang::hours_minutes;
use crate::reader::holds::{self, Holds};
use crate::reader::items::{self, dots_off, Item, Kind};
use crate::reader::order::Order;
use crate::reader::priorityneeds;
use crate::reader::{runner, runners, Kept};
use crate::Error;
use jiff::Timestamp;
use num_traits::ToPrimitive;
use std::collections::HashSet;
use std::hash::BuildHasher;
use std::path::Path;
use std::time::SystemTime;

const CAP: usize = 5;

#[derive(Debug, PartialEq, Eq)]
pub enum Move {
    Back {
        folder: &'static str,
        id: String,
        title: String,
        from: Place,
    },
    Start {
        state: &'static str,
        tmux: &'static str,
        count: usize,
    },
    High {
        folder: &'static str,
        id: String,
        title: String,
        why: String,
    },
}

fn freed(w: &World, e: &Entry) -> bool {
    matches!(e.place, Place::Later | Place::Parked)
        && e.item.cut.is_none()
        && !e.item.needs.is_empty()
        && w.unmet(&e.item.needs).is_empty()
}

fn plan<S: BuildHasher>(
    w: &World,
    holds: &Holds,
    up: &HashSet<String, S>,
    planned: impl Fn(&str) -> bool,
    now: Timestamp,
    lifted: &[String],
) -> Vec<Move> {
    let mut out = Vec::new();
    for (folder, state) in items::lanes() {
        let mut count = w
            .live
            .iter()
            .filter(|e| e.folder == folder && e.place == Place::Queued)
            .count();
        let free: Vec<&Entry> = w
            .live
            .iter()
            .filter(|e| e.folder == folder && freed(w, e))
            .collect();
        let items: Vec<Item> = free.iter().map(|e| e.item.clone()).collect();
        let mut order = Order {
            items: &items,
            turn: 0,
            now,
        }
        .picks();
        order.sort_by_key(|&i| items[i].kind != Kind::Bug);
        for i in order {
            if count >= CAP {
                break;
            }
            let e = free[i];
            out.push(Move::Back {
                folder,
                id: e.item.id.clone(),
                title: dots_off(&e.item.title),
                from: e.place,
            });
            count += 1;
        }
        let held = holds.stop.is_some()
            || holds.pause.is_some()
            || holds.lanes.contains_key(state)
            || holds.stops.contains_key(state)
            || holds.off.iter().any(|o| o == folder);
        if count > 0 && !held {
            if let Some(tmux) = runner::tmux_of(state).filter(|t| !up.contains(*t) && !planned(t)) {
                out.push(Move::Start { state, tmux, count });
            }
        }
    }
    out.extend(highs(w, now.as_second(), lifted));
    out
}

fn highs(w: &World, now: i64, lifted: &[String]) -> Vec<Move> {
    let (mut out, mut seen) = (vec![], HashSet::new());
    for l in stuck::looks(w, now) {
        let Some((h, _)) = l.head.filter(|(h, _)| {
            h.place == Place::Queued
                && !lifted.contains(&h.item.id)
                && !Setter::holds(h.item.priority_by.as_deref())
        }) else {
            continue;
        };
        if !seen.insert(h.item.id.as_str()) {
            continue;
        }
        let alone = w
            .live
            .iter()
            .filter(|e| e.folder == h.folder && e.place == Place::Queued)
            .count()
            == 1;
        let title = dots_off(&h.item.title);
        let building = stuck::started(&w.log, h.state).is_some_and(|(t, _)| dots_off(&t) == title);
        if alone || building {
            continue;
        }
        let idle = l.idle.map_or("idle unknown".into(), |i| {
            format!(
                "{} idle",
                hours_minutes(i.to_f64().unwrap_or_default() / 60.0)
            )
        });
        out.push(Move::High {
            folder: h.folder,
            id: h.item.id.clone(),
            title,
            why: format!("{}: {} queued, none can build, {idle}", l.folder, l.queued),
        });
    }
    out
}

fn failed(tools: &Path, what: &str, why: &str) -> String {
    let line = format!("groom could not: {what}: {why}");
    let _ = std::fs::create_dir_all(DevHome::of(tools).join("state"));
    say(tools, &line);
    line
}

fn apply(
    tools: &Path,
    moves: Vec<Move>,
    mut run: impl FnMut(&[&str]) -> Result<(), Error>,
) -> Vec<String> {
    let mut lines = Vec::new();
    for m in moves {
        match m {
            Move::Back {
                folder,
                id,
                title,
                from,
            } => {
                let verb = if from == Place::Parked {
                    "unpark"
                } else {
                    "queue-it"
                };
                match run(&["queuedir", verb, folder, &id]) {
                    Ok(()) => lines.push(format!(
                        "groom moved: {title}: {} → queued, its needs are all done",
                        from.word()
                    )),
                    Err(why) => lines.push(failed(tools, &title, &why.to_string())),
                }
            }
            Move::High {
                folder,
                id,
                title,
                why,
            } => match run(&["priority", folder, &id, "high"]) {
                Ok(()) => lines.push(format!("groom moved: {title}: high; {why}")),
                Err(e) => lines.push(failed(tools, &title, &e.to_string())),
            },
            Move::Start { state, tmux, count } => {
                let cmd = format!("start-{state}");
                match run(&[&cmd]) {
                    Ok(()) => lines.push(format!(
                        "groom started: {tmux}: its lane holds {count} items"
                    )),
                    Err(why) => lines.push(failed(tools, &cmd, &why.to_string())),
                }
            }
        }
    }
    lines
}

fn run_queue(tools: &Path, args: &[&str]) -> Result<(), Error> {
    let by = if args.first() == Some(&"priority") {
        "watchdog"
    } else {
        "the groom"
    };
    let out = Program::part(tools)
        .args(args)
        .env("QUEUE_BY", by)
        .output()?;
    if out.status.success() {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&out.stderr);
    let first = stderr
        .lines()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("failed")
        .trim();
    Err(Error::Failed(first.to_string()))
}

pub fn tend_at<S: BuildHasher>(
    tools: &Path,
    up: &HashSet<String, S>,
    now: i64,
) -> Result<String, Error> {
    let state = DevHome::of(tools).join("state");
    let w = load(tools);
    let holds = holds::read(&mut Kept::default(), &state);
    let ts = Timestamp::from_second(now).unwrap_or_else(|_| Timestamp::now());
    let lifted: Vec<String> = priorityneeds::lifted(&mut Kept::default(), tools)
        .into_iter()
        .map(|(id, _)| id)
        .collect();
    let moves = plan(
        &w,
        &holds,
        up,
        |tmux| runners::planned(&state, tmux, SystemTime::now()),
        ts,
        &lifted,
    );
    Ok(apply(tools, moves, |args| run_queue(tools, args)).join("\n"))
}
