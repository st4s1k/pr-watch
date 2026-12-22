mod checks;
mod stuck;
pub mod sweep;
mod tend;
pub mod world;

use self::checks::Flag;
use self::sweep::{due, key, Seen, Sweep};
pub use self::tend::tend_at;
use self::world::{load, Place, World};
use super::files::{say, update_record};
use super::overlap::files;
use crate::cmds::devhome::DevHome;
use crate::control::SessionHost;
use crate::error::IoAt;
use crate::program::Program;
use crate::reader::items::{dots_off, Kind, Size};
use crate::reader::jobclock;
use crate::reader::procs;
use crate::Error;
use serde_json::{json, Map, Value};
use std::collections::HashSet;
use std::fs;
use std::hash::BuildHasher;
use std::io::ErrorKind;
use std::path::Path;

const USAGE: &str = "usage: groom-check [tick | tend | add <title>... | sweep [--now] | start]";

pub const SWEEP: &str = "pr-watch-groom-sweep";
const HOUR: i64 = 3600;
const RECORD: &str = "state/groom-check.json";

fn up_now() -> Result<HashSet<String>, Error> {
    Ok(procs::panes()?.into_iter().map(|(s, _)| s).collect())
}

fn state_file(tools: &Path) -> std::path::PathBuf {
    DevHome::of(tools).join(RECORD)
}

fn record(tools: &Path) -> Result<Map<String, Value>, Error> {
    let text = match fs::read_to_string(state_file(tools)) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Map::new()),
        read => read.at(RECORD)?,
    };
    serde_json::from_str(&text).map_err(|e| Error::Unread(format!("{RECORD} does not parse: {e}")))
}

fn say_once(tools: &Path, line: &str) {
    let log = fs::read_to_string(DevHome::of(tools).join("state/queue.log")).unwrap_or_default();
    let last = log.lines().rev().find(|l| l.contains(" groom: "));
    if !last.is_some_and(|l| l.ends_with(line)) {
        say(tools, line);
    }
}

fn set_of(o: &Map<String, Value>, k: &str) -> HashSet<String> {
    o.get(k)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_str().map(str::to_string))
        .collect()
}

fn seen_of(o: &Map<String, Value>) -> Seen {
    let n = |k: &str| o.get(k).and_then(Value::as_i64).unwrap_or(0);
    let refills = o
        .get("refills")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_i64)
        .collect();
    let refill_key = o
        .get("refill_key")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    Seen {
        daily: n("daily"),
        full: n("full"),
        decisions: set_of(o, "decisions"),
        flagged: set_of(o, "flagged"),
        refills,
        refill_key,
    }
}

fn fingerprint(tools: &Path) -> String {
    let mut parts = vec![];
    for (folder, _) in crate::reader::items::lanes() {
        for sub in [
            folder.to_string(),
            format!("parked/{folder}"),
            format!("later/{folder}"),
        ] {
            let Ok(names) = fs::read_dir(DevHome::of(tools).join("queue").join(&sub)) else {
                continue;
            };
            for e in names.filter_map(Result::ok) {
                let m = e.metadata().ok();
                let at = m
                    .as_ref()
                    .and_then(|m| m.modified().ok())
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map_or(0, |d| d.as_secs());
                parts.push(format!(
                    "{sub}/{}:{}:{at}",
                    e.file_name().to_string_lossy(),
                    m.map_or(0, |m| m.len())
                ));
            }
        }
    }
    parts.sort();
    sweep::hash(&parts.join("\n"))
}

fn check(tools: &Path, w: &World, now: i64) -> Result<(Vec<Flag>, String), Error> {
    let before = set_of(&record(tools)?, "flagged");
    let flags = checks::all(w, tools, now);
    let keys: HashSet<String> = flags.iter().map(key).collect();
    let fp = fingerprint(tools);
    update_record(&state_file(tools), |s| {
        s.insert("at".into(), json!(now));
        s.insert("queue".into(), json!(fp));
        s.insert(
            "flagged".into(),
            json!(keys.iter().collect::<std::collections::BTreeSet<_>>()),
        );
    })?;
    if keys != before {
        say(
            tools,
            &format!("groom: code check, {} flagged", flags.len()),
        );
    }
    let mut lines: Vec<String> = flags
        .iter()
        .map(|f| format!("{} · {}: {}", f.state, f.title, f.why))
        .collect();
    lines.extend(w.notes.iter().cloned());
    lines.extend(stuck::lines(&stuck::looks(w, now)));
    lines.push(format!(
        "{} flagged, {} other notes",
        flags.len(),
        w.notes.len()
    ));
    Ok((flags, lines.join("\n")))
}

fn news<'a>(w: &'a World, flags: &[Flag], seen: &Seen) -> (Vec<&'a String>, HashSet<String>) {
    let gained = w
        .decisions
        .iter()
        .filter(|t| !seen.decisions.contains(&sweep::hash(t)))
        .collect();
    let fresh = flags
        .iter()
        .filter(|f| !seen.flagged.contains(&key(f)))
        .map(|f| f.title.clone())
        .collect();
    (gained, fresh)
}

pub fn tick_at<S: BuildHasher>(
    tools: &Path,
    up: &HashSet<String, S>,
    now: i64,
) -> Result<String, Error> {
    let said = tick_body(tools, up, now)?;
    let moved = said.lines().rev().find(|line| {
        ["groom moved: ", "groom started: ", "groom could not: "]
            .iter()
            .any(|prefix| line.starts_with(prefix))
    });
    if let Some(line) = moved {
        update_record(&state_file(tools), |s| {
            s.insert("last".into(), json!({"at": now, "line": line}));
        })?;
    }
    Ok(said)
}

fn tick_body<S: BuildHasher>(
    tools: &Path,
    up: &HashSet<String, S>,
    now: i64,
) -> Result<String, Error> {
    let state = match record(tools) {
        Ok(state) => state,
        Err(why) => {
            say_once(tools, &format!("groom: no code check: {why}"));
            tend_at(tools, up, now)?;
            return Err(why);
        }
    };
    let failed = state
        .get("tend_failed")
        .and_then(Value::as_i64)
        .unwrap_or(0);
    let stuck = now - failed < HOUR
        && state.get("tend_failed_queue").and_then(Value::as_str) == Some(&fingerprint(tools));
    let tended = if stuck {
        String::new()
    } else {
        tend_at(tools, up, now)?
    };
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
    let report = if tended.is_empty() {
        report
    } else {
        format!("{tended}\n{report}")
    };
    let seen = seen_of(&state);
    let (gained, fresh) = news(&w, &flags, &seen);
    Ok(
        match due(
            now,
            &seen,
            gained.len(),
            fresh.len(),
            sweep::short_key(&w).as_deref(),
        ) {
            Some(kind) => format!("{report}\nsweep due: {}", kind.word()),
            None => report,
        },
    )
}

fn sweep_now(tools: &Path, now: i64, asked: bool) -> Result<String, Error> {
    let state = record(tools)?;
    let w = load(tools);
    let flags = checks::all(&w, tools, now);
    let seen = seen_of(&state);
    let (gained, fresh) = news(&w, &flags, &seen);
    let short = sweep::short_key(&w);
    let kind = match due(now, &seen, gained.len(), fresh.len(), short.as_deref()) {
        Some(kind) => kind,
        None if asked => Sweep::Weekly,
        None => return Ok(String::new()),
    };
    let mut list = match kind {
        Sweep::Weekly => sweep::all_live(&w),
        Sweep::Daily => sweep::short(&w, seen.daily, &fresh, &gained, |e| {
            e.item.queued_at().unwrap_or(0)
        }),
        Sweep::Refill => vec![],
    };
    if kind != Sweep::Weekly {
        let read: HashSet<&str> = list.iter().map(|e| e.item.id.as_str()).collect();
        let more: Vec<_> = sweep::parked_later(&w)
            .into_iter()
            .filter(|e| !read.contains(e.item.id.as_str()))
            .collect();
        list.extend(more);
    }
    let titles: Vec<String> = w.decisions.iter().map(|t| sweep::hash(t)).collect();
    let keys: Vec<String> = flags.iter().map(key).collect();
    update_record(&state_file(tools), |s| {
        if kind == Sweep::Refill {
            let mut refills: Vec<i64> = seen
                .refills
                .iter()
                .copied()
                .filter(|&at| now - at < jobclock::DAY)
                .collect();
            refills.push(now);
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
        return Ok(String::new());
    }
    let new: Vec<&String> = if kind == Sweep::Daily { gained } else { vec![] };
    let prompt = sweep::prompt(
        tools,
        &w,
        now,
        kind,
        &list,
        &new,
        &sweep::actionable(&flags),
    );
    say(
        tools,
        &format!("groom: {} sweep of {} items", kind.word(), list.len()),
    );
    Ok(json!({"kind": kind.word(), "count": list.len(), "prompt": prompt}).to_string())
}

fn unclean(w: &World, flags: &[Flag], titles: &[String]) -> Vec<String> {
    let mut why = vec![];
    for t in titles {
        let Some(e) = w
            .live
            .iter()
            .find(|e| e.place != Place::Later && dots_off(&e.item.title) == dots_off(t))
        else {
            why.push(format!("{t}: not in a queue folder"));
            continue;
        };
        if flags
            .iter()
            .any(|f| f.state == e.state && f.title == dots_off(&e.item.title))
        {
            why.push(format!("{t}: the code check flags it"));
        }
        let mine = files(&e.text, e.folder, &w.tracked);
        if let Some(o) = w.live.iter().find(|o| {
            o.item.id != e.item.id
                && o.place != Place::Later
                && !mine.is_disjoint(&files(&o.text, o.folder, &w.tracked))
        }) {
            why.push(format!("{t}: shares a file with {}", o.item.title));
        }
        let rule = match (&e.item.kind, e.item.size) {
            _ if e.item.title.starts_with("Move-out:") => Some("a Move-out folds into a wave"),
            (Kind::Docs, _) => Some("docs items fold"),
            (Kind::Other(_), _) => Some("its kind is not in the Kinds line"),
            (_, Size::XL) => Some("an XL is split"),
            _ => None,
        };
        if let Some(r) = rule {
            why.push(format!("{t}: {r}"));
        }
    }
    why
}

pub fn run_at(tools: &Path, args: &[String], now: i64) -> Result<String, Error> {
    match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        [] => check(tools, &load(tools), now).map(|(_, report)| report),
        ["tick"] => tick_at(tools, &up_now()?, now),
        ["tend"] => tend_at(tools, &up_now()?, now),
        ["sweep"] => sweep_now(tools, now, false),
        ["sweep", "--now"] => sweep_now(tools, now, true),
        ["start"] => start(tools),
        ["add", titles @ ..] if !titles.is_empty() => {
            let w = load(tools);
            let flags = checks::all(&w, tools, now);
            let titles: Vec<String> = titles
                .iter()
                .map(std::string::ToString::to_string)
                .collect();
            let why = unclean(&w, &flags, &titles);
            Ok(if why.is_empty() {
                "clean".into()
            } else {
                format!("not clean: {}", why.join("; "))
            })
        }
        _ => Err(Error::Usage(USAGE.to_string())),
    }
}

pub fn start_with(
    tools: &Path,
    has: impl Fn(&str) -> bool,
    spawn: impl FnOnce(&str, &str) -> Result<(), Error>,
) -> Result<String, Error> {
    if has(SWEEP) {
        return Ok("a sweep already runs".into());
    }
    spawn(
        SWEEP,
        &format!("PRW_GROOM_NOW=1 {} groom sweep", Program::run_line(tools)),
    )?;
    Ok(format!(
        "sweep started: {}",
        crate::control::attach_hint(SWEEP)
    ))
}

fn start(tools: &Path) -> Result<String, Error> {
    let m = crate::control::mux(tools)?;
    start_with(
        tools,
        |name| m.has(name),
        |name, command| {
            m.start(name, command);
            m.has(name)
                .then_some(())
                .ok_or_else(|| Error::Failed("session host did not start the sweep".to_string()))
        },
    )
}

pub fn run(tools: &Path, args: &[String]) -> Result<String, Error> {
    let now = jiff::Timestamp::now().as_second();
    if args == ["sweep"] && std::env::var_os("PRW_GROOM_NOW").is_some_and(|v| v == "1") {
        return run_at(tools, &["sweep".into(), "--now".into()], now);
    }
    run_at(tools, args, now)
}
