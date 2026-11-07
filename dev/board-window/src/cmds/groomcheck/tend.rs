// The groom's code step (`prw-dev run groom-check tend`, and the start of `tick`): a later or parked item whose needs are
// all done goes back to its lane while the lane holds under 5 items, bug first, then in the runner's order. A runner that is
// down while its lane holds an item starts again, unless you stopped, paused or switched it off.
use super::world::{load, Entry, Fate, Place, World};
use crate::cmds::files::say;
use crate::reader::holds::{self, Holds};
use crate::reader::items::{self, dots_off, Item, Kind};
use crate::reader::{order, runner, runners, Kept};
use jiff::Timestamp;
use std::collections::HashSet;
use std::path::Path;
use std::process::Command;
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
}

fn freed(w: &World, e: &Entry) -> bool {
    matches!(e.place, Place::Later | Place::Parked)
        && e.item.cut.is_none()
        && !e.item.needs.is_empty()
        && e.item.needs.iter().all(|n| matches!(w.fates.get(n), Some((_, Fate::Done))))
}

fn plan(w: &World, holds: &Holds, up: &HashSet<String>, planned: impl Fn(&str) -> bool, now: Timestamp) -> Vec<Move> {
    let mut out = Vec::new();
    for (folder, state) in items::lanes() {
        let mut count = w.live.iter().filter(|e| e.folder == folder && e.place == Place::Queued).count();
        let free: Vec<&Entry> = w.live.iter().filter(|e| e.folder == folder && freed(w, e)).collect();
        let items: Vec<Item> = free.iter().map(|e| e.item.clone()).collect();
        let mut order = order::order(&items, 0, now);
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
    out
}

fn failed(tools: &Path, what: &str, why: &str) -> String {
    let line = format!("groom could not: {what}: {why}");
    let _ = std::fs::create_dir_all(tools.join("state"));
    say(tools, &line);
    line
}

fn apply(tools: &Path, moves: Vec<Move>, mut run: impl FnMut(&[&str]) -> Result<(), String>) -> Vec<String> {
    let mut lines = Vec::new();
    for m in moves {
        match m {
            Move::Back { folder, id, title, from } => {
                let verb = if from == Place::Parked { "unpark" } else { "queue-it" };
                match run(&["queuedir", verb, folder, &id]) {
                    Ok(()) => lines.push(format!("groom moved: {title}: {} → queued, its needs are all done", from.word())),
                    Err(why) => lines.push(failed(tools, &title, &why)),
                }
            }
            Move::Start { state, tmux, count } => {
                let cmd = format!("start-{state}");
                match run(&[&cmd]) {
                    Ok(()) => lines.push(format!("groom started: {tmux}: its lane holds {count} items")),
                    Err(why) => lines.push(failed(tools, &cmd, &why)),
                }
            }
        }
    }
    lines
}

fn run_queue(tools: &Path, args: &[&str]) -> Result<(), String> {
    let out = Command::new(tools.join("run-queue.sh"))
        .args(args)
        .env("QUEUE_BY", "the groom")
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&out.stderr);
    let first = stderr.lines().find(|l| !l.trim().is_empty()).unwrap_or("failed").trim();
    Err(first.to_string())
}

pub fn tend_at(tools: &Path, up: &HashSet<String>, now: i64) -> Result<String, String> {
    let state = tools.join("state");
    let w = load(tools);
    let holds = holds::read(&mut Kept::default(), &state);
    let ts = Timestamp::from_second(now).unwrap_or_else(|_| Timestamp::now());
    let moves = plan(&w, &holds, up, |tmux| runners::planned(&state, tmux, SystemTime::now()), ts);
    Ok(apply(tools, moves, |args| run_queue(tools, args)).join("\n"))
}
