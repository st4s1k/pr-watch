// `prw-dev run groom-check`: the queue groom's code, no model and no usage (the maintainer, 2026-11-06 10:27: "I need a
// scheduled or conditional grooming sweep of all queue items, in all quques, for consistency and relevance, it should be
// in rust in the devboard app"). It reads every lane, parked and later, and writes what it finds as asks into
// state/groom.json, the file the devboard shows under "Waiting on the side". It drops nothing.
//   groom-check                  the checks now; the asks written whole (each ask of this check replaced by today's)
//   groom-check tick             the watchdog's call: tend at every look, then the checks at most once an hour and when
//                                the queue changed; the line "sweep due: daily|weekly|refill" when the model should sweep
//   groom-check tend             later or parked items whose needs are all done go back (under 5, bug first); a down
//                                runner whose lane holds an item starts
//   groom-check add <title>...   "clean" when the code finds nothing about those just-added items (no flag, no shared
//                                file, no fold or pin rule that wants the model), else "not clean: <why>"; reads only
//   groom-check sweep on|off    the model sweeps (daily, weekly, refill) paused or on again; the code check and tend go on, and a
//                                press of Run now still runs one (state/groom-check.json `sweeps_off`, one line in queue.log)
//   groom-check sweep [--now]    when a sweep is due: {"kind", "count", "prompt"} for the session, and the sweep marked
//                                as begun; nothing when none is due. --now (the environment's PRW_GROOM_NOW=1 says it
//                                too): the due one, else the weekly one, due or not
//   groom-check start            the devboard's Run: `run-queue.sh groom sweep` with PRW_GROOM_NOW=1 in the tmux session
//                                the watchdog uses (SWEEP); none while that session lives
mod checks;
mod sweep;
mod tend;
mod world;

use self::checks::Flag;
use self::sweep::{due, key, Seen, Sweep};
pub use self::tend::tend_at;
use self::world::{load, Place, World};
use super::files::{object, say, update_record};
use super::overlap::files;
use crate::reader::items::{dots_off, Kind, Size};
use crate::reader::{order, procs};
use serde_json::{json, Map, Value};
use std::collections::HashSet;
use std::fs;
use std::path::Path;

const USAGE: &str = "usage: groom-check [tick | tend | add <title>... | sweep [--now | on | off] | start]";

/// The tmux session of a model sweep (runner/ts/groomtick.ts: SWEEP): the watchdog starts it, the devboard's Run too
pub const SWEEP: &str = "pr-watch-groom-sweep";
const HOUR: i64 = 3600;

fn up_now() -> HashSet<String> {
    procs::panes().into_iter().map(|(s, _)| s).collect()
}

fn state_file(tools: &Path) -> std::path::PathBuf {
    tools.join("state/groom-check.json")
}

fn set_of(o: &Map<String, Value>, k: &str) -> HashSet<String> {
    o.get(k).and_then(Value::as_array).into_iter().flatten().filter_map(|v| v.as_str().map(str::to_string)).collect()
}

fn seen_of(o: &Map<String, Value>) -> Seen {
    let n = |k: &str| o.get(k).and_then(Value::as_i64).unwrap_or(0);
    let refills = o.get("refills").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_i64).collect();
    let refill_key = o.get("refill_key").and_then(Value::as_str).unwrap_or("").to_string();
    Seen { daily: n("daily"), full: n("full"), decisions: set_of(o, "decisions"), flagged: set_of(o, "flagged"), refills, refill_key }
}

/// The queue's files by name, size and time, as one word: it changes when an item is added, moved, changed or cut
fn fingerprint(tools: &Path) -> String {
    let mut parts = vec![];
    for (folder, _) in crate::reader::items::lanes() {
        for sub in [folder.to_string(), format!("parked/{folder}"), format!("later/{folder}")] {
            let Ok(names) = fs::read_dir(tools.join("queue").join(&sub)) else { continue };
            for e in names.filter_map(Result::ok) {
                let m = e.metadata().ok();
                let at = m.as_ref().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
                parts.push(format!("{sub}/{}:{}:{at}", e.file_name().to_string_lossy(), m.map_or(0, |m| m.len())));
            }
        }
    }
    parts.sort();
    sweep::hash(&parts.join("\n"))
}

fn stamp(at: i64) -> String {
    jiff::Timestamp::from_second(at).map_or_else(|_| String::new(), |t| t.to_zoned(jiff::tz::TimeZone::system()).strftime("%Y-%m-%dT%H:%M:%S").to_string())
}

/// The checks run: asks written, the record kept. The flags, and the report's lines
fn check(tools: &Path, w: &World, now: i64) -> Result<(Vec<Flag>, String), String> {
    let flags = checks::all(w, tools);
    let before = set_of(&object(&state_file(tools)), "flagged");
    let keys: HashSet<String> = flags.iter().map(key).collect();
    update_record(&tools.join("state/groom.json"), |r| {
        if r.get("at").and_then(Value::as_str).is_none() {
            r.insert("at".into(), json!(stamp(now)));
        }
        r.entry("dropped").or_insert_with(|| json!([]));
        let asks = r.entry("asks").or_insert_with(|| json!([]));
        let mine = |a: &Value| a["by"] == "check";
        if let Some(list) = asks.as_array_mut() {
            list.retain(|a| !mine(a));
            list.extend(flags.iter().map(|f| json!({"list": f.state, "title": f.title, "why": f.why, "by": "check"})));
        }
    })?;
    let fp = fingerprint(tools);
    update_record(&state_file(tools), |s| {
        s.insert("at".into(), json!(now));
        s.insert("queue".into(), json!(fp));
        s.insert("flagged".into(), json!(keys.iter().collect::<std::collections::BTreeSet<_>>()));
    })?;
    if keys != before {
        say(tools, &format!("groom: code check, {} flagged", flags.len()));
    }
    let mut lines: Vec<String> = flags.iter().map(|f| format!("{} · {}: {}", f.state, f.title, f.why)).collect();
    lines.extend(w.notes.iter().cloned());
    lines.push(format!("{} flagged, {} other notes", flags.len(), w.notes.len()));
    Ok((flags, lines.join("\n")))
}

/// The DECISIONS titles the last sweep did not see, and the flags new since it
fn news<'a>(w: &'a World, flags: &[Flag], seen: &Seen) -> (Vec<&'a String>, HashSet<String>) {
    let gained = w.decisions.iter().filter(|t| !seen.decisions.contains(&sweep::hash(t))).collect();
    let fresh = flags.iter().filter(|f| !seen.flagged.contains(&key(f))).map(|f| f.title.clone()).collect();
    (gained, fresh)
}

/// The watchdog's call. `tend` looks at every call (a runner that went down, a lane that has a freed item, no reading of the
/// whole queue), the checks at most hourly and when the queue changed. A tend that failed is not tried again within the hour
/// while the queue is the same, so a stuck move is not said at every look.
pub fn tick_at(tools: &Path, up: &HashSet<String>, now: i64) -> Result<String, String> {
    let state = object(&state_file(tools));
    let failed = state.get("tend_failed").and_then(Value::as_i64).unwrap_or(0);
    let stuck = now - failed < HOUR && state.get("tend_failed_queue").and_then(Value::as_str) == Some(&fingerprint(tools));
    let tended = if stuck { String::new() } else { tend_at(tools, up, now)? };
    let fp = fingerprint(tools);
    if tended.contains("groom could not: ") {
        update_record(&state_file(tools), |s| {
            s.insert("tend_failed".into(), json!(now));
            s.insert("tend_failed_queue".into(), json!(fp));
        })?;
    }
    let at = state.get("at").and_then(Value::as_i64).unwrap_or(0);
    if now - at < HOUR && state.get("queue").and_then(Value::as_str) == Some(&fp) {
        return Ok(tended);
    }
    let w = load(tools);
    let (flags, report) = check(tools, &w, now)?;
    let report = if tended.is_empty() { report } else { format!("{tended}\n{report}") };
    let seen = seen_of(&state);
    let (gained, fresh) = news(&w, &flags, &seen);
    Ok(match due(now, &seen, gained.len(), fresh.len(), sweep::short_key(&w).as_deref()).filter(|_| !sweep_off(&state)) {
        Some(kind) => format!("{report}\nsweep due: {}", kind.word()),
        None => report,
    })
}

/// The model sweeps are paused (`groom-check sweep off`). The key is new: the pause of 2026-11-07 13:00 lasted "until part 2" (the
/// maintainer's pick, 12:46 quiz), so the old `sweep_off` is not read
pub fn sweep_off(state: &Map<String, Value>) -> bool {
    state.get("sweeps_off").and_then(Value::as_bool) == Some(true)
}

fn set_sweep(tools: &Path, off: bool) -> Result<String, String> {
    update_record(&state_file(tools), |s| {
        s.remove("sweep_off");
        s.insert("sweeps_off".into(), json!(off));
    })?;
    say(tools, if off { "groom: model sweeps off" } else { "groom: model sweeps on" });
    Ok(String::new())
}

fn sweep_now(tools: &Path, now: i64, asked: bool) -> Result<String, String> {
    let (w, state) = (load(tools), object(&state_file(tools)));
    let flags = checks::all(&w, tools);
    let seen = seen_of(&state);
    let (gained, fresh) = news(&w, &flags, &seen);
    let short = sweep::short_key(&w);
    let kind = match due(now, &seen, gained.len(), fresh.len(), short.as_deref()).filter(|_| asked || !sweep_off(&state)) {
        Some(kind) => kind,
        None if asked => Sweep::Weekly,
        None => return Ok(String::new()),
    };
    let mut list = match kind {
        Sweep::Weekly => sweep::all_live(&w),
        Sweep::Daily => sweep::short(&w, seen.daily, &fresh, &gained, |e| order::queued(&e.item).unwrap_or(0)),
        Sweep::Refill => vec![],
    };
    if kind != Sweep::Weekly {
        let read: HashSet<&str> = list.iter().map(|e| e.item.id.as_str()).collect();
        let more: Vec<_> = sweep::parked_later(&w).into_iter().filter(|e| !read.contains(e.item.id.as_str())).collect();
        list.extend(more); // every later and parked item, each once
    }
    let titles: Vec<String> = w.decisions.iter().map(|t| sweep::hash(t)).collect();
    let keys: Vec<String> = flags.iter().map(key).collect();
    update_record(&state_file(tools), |s| {
        if kind == Sweep::Refill {
            let mut refills: Vec<i64> = seen.refills.iter().copied().filter(|&at| now - at < sweep::DAY).collect();
            refills.push(now); // a refill leaves the daily time, the decisions and the flags alone
            s.insert("refills".into(), json!(refills));
        } else {
            s.insert("daily".into(), json!(now));
            if kind == Sweep::Weekly {
                s.insert("full".into(), json!(now));
            }
            s.insert("decisions".into(), json!(titles));
            s.insert("flagged".into(), json!(keys));
        }
        s.insert("refill_key".into(), json!(short.unwrap_or_default()));
    })?;
    if list.is_empty() {
        return Ok(String::new()); // a day with nothing to read: marked, no session
    }
    let new: Vec<&String> = if kind == Sweep::Daily { gained } else { vec![] };
    let prompt = sweep::prompt(tools, &w, now, kind, &list, &new, &flags);
    say(tools, &format!("groom: {} sweep of {} items", kind.word(), list.len()));
    Ok(json!({"kind": kind.word(), "count": list.len(), "prompt": prompt}).to_string())
}

/// Why the model should look at these just-added items, or none
fn unclean(w: &World, flags: &[Flag], titles: &[String]) -> Vec<String> {
    let mut why = vec![];
    for t in titles {
        let Some(e) = w.live.iter().find(|e| e.place != Place::Later && dots_off(&e.item.title) == dots_off(t)) else {
            why.push(format!("{t}: not in a queue folder"));
            continue;
        };
        if flags.iter().any(|f| f.state == e.state && f.title == dots_off(&e.item.title)) {
            why.push(format!("{t}: the code check flags it"));
        }
        let mine = files(&e.text, e.folder, &w.tracked);
        if let Some(o) = w.live.iter().find(|o| o.item.id != e.item.id && o.place != Place::Later && !mine.is_disjoint(&files(&o.text, o.folder, &w.tracked))) {
            why.push(format!("{t}: shares a file with {}", o.item.title));
        }
        let rule = match (&e.item.kind, e.item.size) {
            _ if e.item.title.starts_with("Move-out:") => Some("a Move-out folds into a wave"),
            (Kind::Docs, _) => Some("docs items fold"),
            (Kind::Other(_), _) => Some("its kind is not in the Kinds line"),
            (_, Size::XL) => Some("an XL is split"),
            _ if e.item.pinned == Some(true) => Some("a pin may need moving"),
            _ => None,
        };
        if let Some(r) = rule {
            why.push(format!("{t}: {r}"));
        }
    }
    why
}

pub fn run_at(tools: &Path, args: &[String], now: i64) -> Result<String, String> {
    match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        [] => check(tools, &load(tools), now).map(|(_, report)| report),
        ["tick"] => tick_at(tools, &up_now(), now),
        ["tend"] => tend_at(tools, &up_now(), now),
        ["sweep", "off"] => set_sweep(tools, true),
        ["sweep", "on"] => set_sweep(tools, false),
        ["sweep"] => sweep_now(tools, now, false),
        ["sweep", "--now"] => sweep_now(tools, now, true),
        ["start"] => start(tools),
        ["add", titles @ ..] if !titles.is_empty() => {
            let w = load(tools);
            let flags = checks::all(&w, tools);
            let titles: Vec<String> = titles.iter().map(|t| t.to_string()).collect();
            let why = unclean(&w, &flags, &titles);
            Ok(if why.is_empty() { "clean".into() } else { format!("not clean: {}", why.join("; ")) })
        }
        _ => Err(USAGE.into()),
    }
}

/// Starts the sweep session unless one lives: `has` says whether a tmux session of that name runs, `spawn` starts one
/// detached with its command. The sweep is asked for now (PRW_GROOM_NOW), as the Run button means it
pub fn start_with(tools: &Path, has: impl Fn(&str) -> bool, spawn: impl FnOnce(&str, &str) -> Result<(), String>) -> Result<String, String> {
    if has(SWEEP) {
        return Ok("a sweep already runs".into());
    }
    spawn(SWEEP, &format!("PRW_GROOM_NOW=1 {}/run-queue.sh groom sweep", tools.display()))?;
    Ok(format!("sweep started: tmux attach -t {SWEEP}"))
}

fn tmux(args: &[&str]) -> Result<bool, String> {
    let status = std::process::Command::new("tmux").args(args).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status();
    status.map(|s| s.success()).map_err(|e| format!("tmux: {e}"))
}

fn start(tools: &Path) -> Result<String, String> {
    start_with(tools, |name| tmux(&["has-session", "-t", name]).unwrap_or(false), |name, command| {
        tmux(&["new-session", "-d", "-s", name, command]).and_then(|ok| ok.then_some(()).ok_or_else(|| "tmux did not start the sweep".to_string()))
    })
}

pub fn run(tools: &Path, args: &[String]) -> Result<String, String> {
    let now = jiff::Timestamp::now().as_second();
    // the sweep the Run button started asks for itself: the groom's sweep call is `groom-check sweep`, no more
    if args == ["sweep"] && std::env::var_os("PRW_GROOM_NOW").is_some_and(|v| v == "1") {
        return run_at(tools, &["sweep".into(), "--now".into()], now);
    }
    run_at(tools, args, now)
}
