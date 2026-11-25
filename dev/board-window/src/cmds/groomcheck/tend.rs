// The groom's code step (`prw-dev run groom-check tend`, and the start of `tick`): a later or parked item whose needs are
// all done goes back to its lane while the lane holds under 5 items, bug first, then in the runner's order. A runner that is
// down while its lane holds an item starts again, unless you stopped, paused or switched it off. The head of a lane that
// cannot build (every queued item waits on needs) is marked VIP in its own lane, once.
use super::stuck;
use super::world::{load, Entry, Place, World};
use crate::cmds::devhome::DevHome;
use crate::cmds::files::say;
use crate::program::Program;
use crate::reader::hang::hours_minutes;
use crate::reader::holds::{self, Holds};
use crate::reader::items::{self, dots_off, Item, Kind};
use crate::reader::order::Order;
use crate::reader::vipneeds;
use crate::reader::{runner, runners, Kept};
use crate::Error;
use jiff::Timestamp;
use std::collections::HashSet;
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
    Vip {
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

fn plan(
    w: &World,
    holds: &Holds,
    up: &HashSet<String>,
    planned: impl Fn(&str) -> bool,
    now: Timestamp,
    vip: &[String],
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
        // `waits` is left out on purpose: a runner the usage gate paused still restarts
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
    out.extend(vips(w, now.as_second(), vip));
    out
}

/// The head of each lane that cannot build is marked VIP in its own lane, unless `vip` (the ids the marks lift) holds it, it is alone in
/// its lane or started
fn vips(w: &World, now: i64, vip: &[String]) -> Vec<Move> {
    let (mut out, mut seen) = (vec![], HashSet::new());
    for l in stuck::looks(w, now) {
        let Some((h, _)) = l
            .head
            .filter(|(h, _)| h.place == Place::Queued && !vip.contains(&h.item.id))
        else {
            continue;
        };
        if !seen.insert(h.item.id.as_str()) {
            continue; // two stuck lanes with one head: one mark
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
            format!("{} idle", hours_minutes(i as f64 / 60.0))
        });
        out.push(Move::Vip {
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
    let _ = std::fs::create_dir_all(DevHome::of(&tools).join("state"));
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
            Move::Vip {
                folder,
                id,
                title,
                why,
            } => match run(&["vip", folder, &id]) {
                Ok(()) => lines.push(format!("groom moved: {title}: VIP; {why}")),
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
    let out = Program::part(tools)
        .args(args)
        .env("QUEUE_BY", "the groom")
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

pub fn tend_at(tools: &Path, up: &HashSet<String>, now: i64) -> Result<String, Error> {
    let state = DevHome::of(&tools).join("state");
    let w = load(tools);
    let holds = holds::read(&mut Kept::default(), &state);
    let ts = Timestamp::from_second(now).unwrap_or_else(|_| Timestamp::now());
    let vip = vipneeds::lifted(&mut Kept::default(), tools);
    let moves = plan(
        &w,
        &holds,
        up,
        |tmux| runners::planned(&state, tmux, SystemTime::now()),
        ts,
        &vip,
    );
    Ok(apply(tools, moves, |args| run_queue(tools, args)).join("\n"))
}
