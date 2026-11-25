// The Tools lane's item in flight (the read in Rust, part 8). Whoever builds a tools item writes state/tools-flight.json at each
// stage with `prw-dev run tools-flight`: its item, size, kind, stage (build, check, merge, live or done), since when, a note,
// who builds it (the runner or you by hand), when each stage began (at{}), how long a pause held each (held{}, seconds) and a
// failed check (failed{what, at}). Four stages: Build and Check run, with their minutes; Merge (onto main, pushed) and Live (the
// clone took it, the runners restarted) are held, with no counter. Done before the stage it is in, waiting after. No record, or one
// that says done, is no item in flight; a record that is no JSON, or says a stage, size, kind or builder the window does not
// know, is an error shown red, not an empty lane. A stage ends at the next one's start only when that is not before its own
// (a time left by the part before ends nothing). An item built in parts has a Parts row (partsrow.rs), and Build says its
// session's last step (laststep.rs). It was tools.ts in devboard/hooks/reader/.
use super::buildcosts::{self, Built};
use super::flight::{hm, By, Flight, InFlight};
use super::hang::hours_minutes;
use super::holds::{iso, tools_paused_at};
use super::items::{self, dots_off, same_title, Kind, Size};
use super::laststep::LastStep;
use super::partsrow;
use super::sessions::{Cost, Sessions};
use super::shipping::StageState;
use super::stages::{Stage, StageName};
use super::vipneeds;
use super::{text, Kept};
use crate::cmds::devhome::DevHome;
use crate::error::IoAt;
use crate::Error;
use jiff::Timestamp;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

/// A failed check a fix session works on: what failed and when
#[derive(Clone, Debug, PartialEq)]
pub struct Failed {
    pub what: String,
    pub at: Timestamp,
}

/// state/tools-flight.json as whoever builds wrote it
#[derive(Clone, Debug, PartialEq)]
pub struct Record {
    pub item: String,
    pub size: Option<Size>,
    pub kind: Option<Kind>,
    pub by: By,
    /// Build, Check, Merge or Live
    pub stage: StageName,
    /// When the stage it is in began; none when the record names no time
    pub since: Option<Timestamp>,
    pub note: String,
    /// When each stage began, by its key (build, check, merge, live)
    pub at: BTreeMap<String, Timestamp>,
    /// How long a pause held each stage, seconds
    pub held: BTreeMap<String, u64>,
    pub failed: Option<Failed>,
    /// The branch the item is built on ("tools/<name>"); none when the record names none
    pub branch: String,
}

const FILE: &str = "state/tools-flight.json";

/// The four stages in order: their key in the record, their words and their share of the journey bar
const STAGES: [(StageName, &str, &str, &str, f64); 4] = [
    (StageName::Build, "build", "", "built", 6.0),
    (
        StageName::Check,
        "check",
        "tests and the type check",
        "passed",
        2.0,
    ),
    (
        StageName::Merge,
        "merge",
        "onto main, pushed",
        "merged",
        1.0,
    ),
    (
        StageName::Live,
        "live",
        "after the runners' restart",
        "live",
        1.0,
    ),
];

/// A time the record names, or why it is none
fn time(what: &str, v: &Value) -> Result<Timestamp, Error> {
    v.as_str()
        .and_then(iso)
        .ok_or_else(|| Error::Unread(format!("{FILE}: {what} {v} is not a time")))
}

/// Seconds a pause held a stage: a number, or the digits of one
fn seconds(stage: &str, v: &Value) -> Result<u64, Error> {
    let given = v
        .as_f64()
        .or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()));
    given
        .filter(|x| x.is_finite())
        .map(|x| x.max(0.0) as u64)
        .ok_or_else(|| {
            Error::Unread(format!(
                "{FILE}: held {stage} {v} is not a number of seconds"
            ))
        })
}

/// The record in the file's text: none when it names no item or its stage is done; an error for anything it cannot take
fn parse(said: &str) -> Result<Option<Record>, Error> {
    let v: Value = serde_json::from_str(said)
        .map_err(|e| Error::Unread(format!("{FILE} is not JSON: {e}")))?;
    if !v.is_object() {
        return Err(Error::Unread(format!("{FILE} is not a record")));
    }
    let item = text(&v, "item");
    let stage = Some(text(&v, "stage"))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "build".into());
    if item.is_empty() || stage == "done" {
        return Ok(None);
    }
    let word = |key: &str| Some(text(&v, key)).filter(|w| !w.is_empty());
    let stage = STAGES
        .iter()
        .find(|s| s.1 == stage)
        .map(|s| s.0)
        .ok_or_else(|| {
            Error::Unread(format!(
                "{FILE}: stage \"{stage}\" is not build, check, merge, live or done"
            ))
        })?;
    let size = word("size")
        .map(|w| {
            serde_json::from_value(Value::String(w.clone()))
                .map_err(|_| Error::Unread(format!("{FILE}: size \"{w}\" is not S, M, L or XL")))
        })
        .transpose()?;
    let kind = word("kind")
        .map(|w| {
            serde_json::from_value(Value::String(w.clone()))
                .map_err(|_| Error::Unread(format!("{FILE}: kind \"{w}\" is not a kind")))
        })
        .transpose()?;
    let by = match word("by").as_deref() {
        None | Some("runner") => By::Runner,
        Some("hand") => By::Hand,
        Some(other) => {
            return Err(Error::Unread(format!(
                "{FILE}: by \"{other}\" is neither runner nor hand"
            )))
        }
    };
    let since = word("since")
        .map(|_| time("since", &v["since"]))
        .transpose()?;
    let at = v["at"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(k, t)| Ok((k.clone(), time(&format!("at {k}"), t)?)))
        .collect::<Result<_, Error>>()?;
    let held = v["held"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(k, n)| Ok((k.clone(), seconds(k, n)?)))
        .collect::<Result<_, Error>>()?;
    let failed = match &v["failed"] {
        Value::Object(_) => Some(Failed {
            what: text(&v["failed"], "what"),
            at: time("failed.at", &v["failed"]["at"])?,
        }),
        _ => None,
    };
    Ok(Some(Record {
        item: dots_off(&item),
        size,
        kind,
        by,
        stage,
        since,
        note: text(&v, "note"),
        at,
        held,
        failed,
        branch: text(&v, "branch"),
    }))
}

/// The record whoever builds wrote: none when there is none or its stage is done; why it cannot be read otherwise
pub fn record(kept: &mut Kept, state: &Path) -> Result<Option<Record>, Error> {
    kept.read(&state.join("tools-flight.json"))
        .map_or(Ok(None), |said| parse(&said))
}

/// A stage's minutes: its wall clock from `start` to `end` (to `stop` while it is the one running, or now), less the time a pause
/// held it before (`held`, seconds, which Resume adds); none without a start
fn minutes(
    start: Option<Timestamp>,
    end: Option<Timestamp>,
    stop: Timestamp,
    held: u64,
) -> Option<u64> {
    let wall = (end.unwrap_or(stop).as_second() - start?.as_second()).max(0) as u64 / 60;
    Some(wall.saturating_sub(held / 60))
}

/// The stages: done before the one the item is in, that one running (Build, Check: their minutes) or held (Merge, Live: no
/// counter), waiting after. `paused`: when the build was paused, where the stage it is in stops counting
fn stages(r: &Record, paused: Option<Timestamp>, now: Timestamp) -> Vec<Stage> {
    let mut at = r.at.clone();
    let current = STAGES.iter().position(|s| s.0 == r.stage).unwrap_or(0);
    if let Some(since) = r.since {
        at.entry(STAGES[current].1.to_string()).or_insert(since);
    }
    let time = |i: usize| STAGES.get(i).and_then(|s| at.get(s.1)).copied();
    STAGES
        .iter()
        .enumerate()
        .map(|(i, &(name, key, waits, done, weight))| {
            let timed = i < 2;
            let stop = if i == current {
                paused.unwrap_or(now)
            } else {
                now
            };
            let start = time(i);
            let end = time(i + 1).filter(|end| start.is_none_or(|start| *end >= start)); // an end before its start is the part before's
            let took = minutes(start, end, stop, r.held.get(key).copied().unwrap_or(0));
            match i.cmp(&current) {
                std::cmp::Ordering::Less => match took.filter(|_| timed) {
                    Some(m) => {
                        Stage::new(name, StageState::Done, m.to_string(), "min", done, weight)
                    }
                    None => Stage::new(name, StageState::Done, "✓", "", done, weight),
                },
                std::cmp::Ordering::Equal => {
                    let detail = Some(r.note.clone())
                        .filter(|n| !n.is_empty())
                        .unwrap_or_else(|| {
                            if waits.is_empty() {
                                "being built".into()
                            } else {
                                waits.into()
                            }
                        });
                    match (timed, took) {
                        (true, Some(m)) => Stage::new(
                            name,
                            StageState::Running,
                            m.to_string(),
                            "min",
                            detail,
                            weight,
                        )
                        .fraction(0.5),
                        (true, None) => {
                            Stage::new(name, StageState::Running, "–", "", detail, weight)
                                .fraction(0.5)
                        } // no start time: not known
                        (false, _) => Stage::new(name, StageState::Held, "–", "", detail, weight),
                    }
                }
                std::cmp::Ordering::Greater => Stage::waits(name, waits, weight),
            }
        })
        .collect()
}

/// Whether the clone has main: its origin/main is an ancestor of its main. Exit 1 is "not yet"; any other failure is an error
fn clone_has_main(tools: &Path) -> Result<bool, Error> {
    let out = Command::new("git")
        .arg("-C")
        .arg(tools)
        .args(["merge-base", "--is-ancestor", "origin/main", "main"])
        .env("GIT_OPTIONAL_LOCKS", "0")
        .output()
        .at("git merge-base of origin/main failed")?;
    match out.status.code() {
        Some(0) => Ok(true),
        Some(1) => Ok(false),
        _ => Err(Error::Failed(format!(
            "git merge-base of origin/main failed: {}",
            String::from_utf8_lossy(&out.stderr)
                .lines()
                .next()
                .unwrap_or("no reason given")
        ))),
    }
}

/// What the build of this item cost on its own, M units: while it builds, its session's cost so far and nothing else (the tools
/// build before it was another item's); after the build, the tools build that finished and names its title, else the newest;
/// none for an item built by hand, and none when it is not known
fn units(r: &Record, sessions: &Sessions, built: &[Built]) -> Option<f64> {
    if r.by == By::Hand {
        return None;
    }
    if r.stage == StageName::Build {
        let running = sessions
            .runner
            .iter()
            .find(|s| s.lane == "tools" && matches!(s.label.as_str(), "build" | "review"))?; // a review is the build's own stage
        return running.cost.as_ref().ok().and_then(|c| match c {
            Cost::Units(u) => Some(*u),
            Cost::Tokens(_) | Cost::NoReply => None,
        });
    }
    let mine = || built.iter().rev().filter(|b| b.lane == "tools");
    let titled = mine().find(|b| {
        b.ready
            .split_once(' ')
            .is_some_and(|(_, t)| same_title(t, &r.item))
    });
    titled.or_else(|| mine().next()).map(|b| b.units)
}

/// The session id of the tools build that finished and names this item's title, once the build is over; "" while it builds, for
/// an item built by hand, and when no build names it (another item's session is never offered)
fn build_session<'a>(r: &Record, built: &'a [Built]) -> &'a str {
    if r.by == By::Hand || r.stage == StageName::Build {
        return "";
    }
    let titled = |b: &&Built| {
        b.lane == "tools"
            && b.ready
                .split_once(' ')
                .is_some_and(|(_, t)| same_title(t, &r.item))
    };
    built
        .iter()
        .rev()
        .find(titled)
        .map_or("", |b| b.sid.as_str())
}

/// The Tools item of this title in dev/queue/tools: its id and its text
fn queued(kept: &mut Kept, tools: &Path, title: &str) -> Option<(String, String)> {
    let found = items::folder(kept, &DevHome::of(tools).join("queue"), "tools")
        .rows
        .into_iter()
        .find(|(i, _, _)| same_title(&i.title, title));
    found.map(|(i, md, _)| (i.id, md))
}

/// The build session's last step and its age at `stop` (now, or when a pause began); none past Build, or with no step yet
fn last_step(r: &Record, sessions: &Sessions, stop: Timestamp) -> Option<LastStep> {
    let s = sessions.runner.iter().find(|s| {
        r.stage == StageName::Build
            && s.lane == "tools"
            && matches!(s.label.as_str(), "build" | "review")
    })?;
    let age = (stop.as_second() - s.step_at?).max(0) as u64;
    Some(LastStep {
        words: s.step_words.clone(),
        age,
    })
    .filter(|l| !l.words.is_empty())
}

/// The item in flight of the Tools lane, or why it cannot be made; `record` as read, `lines` the lane's lines of queue.log
pub fn read(
    kept: &mut Kept,
    tools: &Path,
    record: &Result<Option<Record>, Error>,
    sessions: &Sessions,
    built: &[Built],
    lines: &[String],
    now: Timestamp,
) -> Result<InFlight, Error> {
    let Some(r) = record.as_ref().map_err(Error::again)? else {
        return Ok(InFlight::Nothing);
    };
    let paused = tools_paused_at(kept, &DevHome::of(tools).join("state"));
    let mut all = stages(r, paused, now);
    all[0].session = build_session(r, built).into();
    let stop = paused.unwrap_or(now);
    if let (StageName::Check, Some(f)) = (r.stage, &r.failed) {
        let what = if f.what.is_empty() {
            "check"
        } else {
            f.what.as_str()
        };
        let since = hours_minutes(minutes(Some(f.at), None, stop, 0).unwrap_or(0) as f64);
        let detail = format!("{what} failed · a fix session works on it · {since}");
        all[1] = Stage::new(
            StageName::Check,
            StageState::Failed,
            hm(f.at),
            "",
            detail,
            all[1].weight,
        );
    }
    if r.stage == StageName::Live && r.note.starts_with("waits:") && clone_has_main(tools)? {
        all[3].detail = "waits for the runner".into();
    }
    let began = r.since.map_or(String::new(), hm);
    let (size, kind) = (
        r.size.map_or("", Size::word),
        r.kind.as_ref().map_or("", Kind::word),
    );
    let file = queued(kept, tools, &r.item);
    let where_at = partsrow::Where {
        repo: &tools.join(".."),
        plans: &DevHome::of(tools).join("state/plans"),
        lane: "tools",
    };
    // pushed (Merge on): the text calls the part built, and the next one is not in hand until its build starts
    let in_hand = if matches!(r.stage, StageName::Build | StageName::Check) {
        began.as_str()
    } else {
        ""
    };
    let parts = file
        .as_ref()
        .and_then(|(id, md)| partsrow::read(kept, &where_at, id, md, &r.item, lines, in_hand, now));
    Ok(InFlight::Item(Box::new(Flight {
        item: r.item.clone(),
        commit: String::new(),
        pushed: None,
        size: r.size,
        kind: r.kind.clone(),
        units: units(r, sessions, built),
        usual: buildcosts::expected(built, size, kind).filter(|_| r.by == By::Runner),
        stages: all,
        since: began,
        by: Some(r.by),
        release_eta: String::new(),
        vip: file
            .as_ref()
            .is_some_and(|(id, _)| vipneeds::lifted(kept, tools).contains(id)), // by its id in dev/queue/tools
        check_logs: Some(r.branch.trim_start_matches("tools/"))
            .filter(|b| !b.is_empty())
            .map(|b| ("check".to_string(), format!("sessions/tools-check-{b}.log")))
            .into_iter()
            .collect(),
        parts,
        step: last_step(r, sessions, stop),
    })))
}
