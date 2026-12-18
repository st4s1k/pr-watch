use super::buildcosts::{self, Built};
use super::flight::{hm, By, Flight, InFlight};
use super::hang::hours_minutes;
use super::holds::{iso, tools_paused_at};
use super::itemcosts::Spent;
use super::items::{self, dots_off, same_title, Kind, Priority, Size};
use super::laststep::LastStep;
use super::partsrow::{self, PartsItem};
use super::planstep::{self, Plan};
use super::priorityneeds;
use super::sessions::{Cost, Sessions};
use super::shipping::StageState;
use super::stages::{self, Stage, StageName};
use super::{text, Kept};
use crate::cmds::devhome::DevHome;
use crate::control::worker::{standing_tools, tools_flight};
use crate::error::IoAt;
use crate::standing::{Stage as StandingStage, Standing, SCHEMA_VERSION};
use crate::whole::Whole;
use crate::Error;
use jiff::tz::TimeZone;
use jiff::Timestamp;
use num_traits::ToPrimitive;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

#[derive(Clone, Debug, PartialEq)]
pub struct Failed {
    pub what: String,
    pub at: Timestamp,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Record {
    pub item: String,
    pub size: Option<Size>,
    pub kind: Option<Kind>,
    pub by: By,
    pub stage: StageName,
    pub since: Option<Timestamp>,
    pub note: String,
    pub at: BTreeMap<String, Timestamp>,
    pub held: BTreeMap<String, u64>,
    pub failed: Option<Failed>,
    pub branch: String,
}

const FILE: &str = "state/tools-flight.json";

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

fn time(what: &str, v: &Value) -> Result<Timestamp, Error> {
    v.as_str()
        .and_then(iso)
        .ok_or_else(|| Error::Unread(format!("{FILE}: {what} {v} is not a time")))
}

fn seconds(stage: &str, v: &Value) -> Result<u64, Error> {
    let given = v
        .as_f64()
        .or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()));
    given
        .filter(|x| x.is_finite())
        .map(Whole::unsigned)
        .ok_or_else(|| {
            Error::Unread(format!(
                "{FILE}: held {stage} {v} is not a number of seconds"
            ))
        })
}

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

fn parse_standing(v: &Value, file: &str) -> Result<Option<Record>, Error> {
    let Some(version) = v.get("version").and_then(Value::as_u64) else {
        return Ok(None);
    };
    if version == 0 || version > u64::from(SCHEMA_VERSION) {
        return Ok(None);
    }
    let s: Standing = serde_json::from_value(v.clone())
        .map_err(|e| Error::Unread(format!("{file} is not standing: {e}")))?;
    if s.item.is_empty() || s.stage == StandingStage::Idle || s.stop.is_some() {
        return Ok(None);
    }
    let stage = match s.stage {
        StandingStage::Plan | StandingStage::Build | StandingStage::Review => StageName::Build,
        StandingStage::Check | StandingStage::Tests | StandingStage::Fix => StageName::Check,
        StandingStage::Merge | StandingStage::Push | StandingStage::Rebase => StageName::Merge,
        StandingStage::Live | StandingStage::Release => StageName::Live,
        _ => return Ok(None),
    };
    let meta = s.tools.unwrap_or_default();
    let by = match meta.by.as_str() {
        "" | "runner" => By::Runner,
        "hand" => By::Hand,
        other => {
            return Err(Error::Unread(format!(
                "{file}: by \"{other}\" is neither runner nor hand"
            )))
        }
    };
    if by == By::Runner
        && matches!(stage, StageName::Build | StageName::Check)
        && s.pid > 0
        && !crate::cmds::files::alive(s.pid)
    {
        return Ok(None);
    }
    let size = (!meta.size.is_empty())
        .then(|| {
            serde_json::from_value(Value::String(meta.size.clone())).map_err(|_| {
                Error::Unread(format!(
                    "{file}: size \"{}\" is not S, M, L or XL",
                    meta.size
                ))
            })
        })
        .transpose()?;
    let kind = (!meta.kind.is_empty())
        .then(|| {
            serde_json::from_value(Value::String(meta.kind.clone()))
                .map_err(|_| Error::Unread(format!("{file}: kind \"{}\" is not a kind", meta.kind)))
        })
        .transpose()?;
    let since = (s.since > 0)
        .then(|| Timestamp::from_second(s.since).ok())
        .flatten();
    let mut at = BTreeMap::new();
    for (k, raw) in meta.at_stages {
        let t = iso(&raw)
            .ok_or_else(|| Error::Unread(format!("{file}: at {k} {raw} is not a time")))?;
        at.insert(k, t);
    }
    let failed = meta
        .failed
        .map(|f| {
            let t = iso(&f.at).ok_or_else(|| {
                Error::Unread(format!("{file}: failed.at {} is not a time", f.at))
            })?;
            Ok::<_, Error>(Failed {
                what: f.what,
                at: t,
            })
        })
        .transpose()?;
    Ok(Some(Record {
        item: dots_off(&s.item),
        size,
        kind,
        by,
        stage,
        since,
        note: meta.note,
        at,
        held: meta.held,
        failed,
        branch: meta.branch,
    }))
}

pub fn record(kept: &mut Kept, state: &Path, file: &str) -> Result<Option<Record>, Error> {
    let Some(said) = kept.read(&state.join(file)) else {
        return Ok(None);
    };
    let v: Value = serde_json::from_str(&said)
        .map_err(|e| Error::Unread(format!("{FILE} is not JSON: {e}")))?;
    if !v.is_object() {
        return Err(Error::Unread(format!("{FILE} is not a record")));
    }
    if v.get("version").is_some() {
        return parse_standing(&v, file);
    }
    parse(&said)
}

pub fn record_for(kept: &mut Kept, state: &Path, n: u32) -> Result<Option<Record>, Error> {
    let file = standing_tools(n);
    if kept.read(&state.join(&file)).is_some() {
        return record(kept, state, &file);
    }
    record(kept, state, &tools_flight(n))
}

fn minutes(
    start: Option<Timestamp>,
    end: Option<Timestamp>,
    stop: Timestamp,
    held: u64,
) -> Option<u64> {
    let wall = (end.unwrap_or(stop).as_second() - start?.as_second())
        .max(0)
        .cast_unsigned()
        / 60;
    Some(wall.saturating_sub(held / 60))
}

fn timed_stages(r: &Record, paused: Option<Timestamp>, now: Timestamp) -> Vec<Stage> {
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
            let end = time(i + 1).filter(|end| start.is_none_or(|start| *end >= start));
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
                        }
                        (false, _) => Stage::new(name, StageState::Held, "–", "", detail, weight),
                    }
                }
                std::cmp::Ordering::Greater => Stage::waits(name, waits, weight),
            }
        })
        .collect()
}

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

fn units(r: &Record, sessions: &Sessions, built: &[Built]) -> Option<f64> {
    if r.by == By::Hand {
        return None;
    }
    if r.stage == StageName::Build {
        let running = sessions
            .runner
            .iter()
            .find(|s| s.lane == "tools" && matches!(s.label.as_str(), "build" | "review"))?;
        return running.cost.as_ref().ok().and_then(|c| match c {
            Cost::Units(u) => Some(*u),
            Cost::Tokens(_) | Cost::NoReply | Cost::Estimate(_) => None,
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

fn finished_built<'a>(r: &Record, built: &'a [Built]) -> Option<&'a Built> {
    if r.by == By::Hand || r.stage == StageName::Build {
        return None;
    }
    let titled = |b: &&Built| {
        b.lane == "tools"
            && b.ready
                .split_once(' ')
                .is_some_and(|(_, t)| same_title(t, &r.item))
    };
    built.iter().rev().find(titled)
}

fn queued(kept: &mut Kept, tools: &Path, title: &str) -> Option<(String, String, Priority)> {
    let found = items::folder(kept, &DevHome::of(tools).join("queue"), "tools")
        .rows
        .into_iter()
        .find(|(i, _, _)| same_title(&i.title, title));
    found.map(|(i, md, _)| {
        let level = i.priority();
        (i.id, md, level)
    })
}

fn last_step(r: &Record, sessions: &Sessions, stop: Timestamp) -> Option<LastStep> {
    let s = sessions.runner.iter().find(|s| {
        r.stage == StageName::Build
            && s.lane == "tools"
            && matches!(s.label.as_str(), "build" | "review")
    })?;
    let age = (stop.as_second() - s.step_at?).max(0).cast_unsigned();
    Some(LastStep {
        words: s.step_words.clone(),
        age,
    })
    .filter(|l| !l.words.is_empty())
}

fn plan_of(
    kept: &mut Kept,
    tools: &Path,
    r: &Record,
    sessions: &Sessions,
    lines: &[String],
) -> Option<Plan> {
    let running = sessions
        .runner
        .iter()
        .find(|s| r.stage == StageName::Build && s.lane == "tools" && s.label == "plan");
    match running {
        Some(s) => Some(Plan::running(Some(s), s.minutes, s.minutes * 60)),
        None => planstep::seen(kept, tools, lines, "tools", &r.item),
    }
}

pub fn read(
    kept: &mut Kept,
    tools: &Path,
    record: &Result<Option<Record>, Error>,
    sessions: &Sessions,
    spent: &Spent,
    lines: &[String],
    now: Timestamp,
) -> Result<InFlight, Error> {
    let Some(r) = record.as_ref().map_err(Error::again)? else {
        return Ok(InFlight::Nothing);
    };
    let paused = tools_paused_at(kept, &DevHome::of(tools).join("state"));
    let mut all = timed_stages(r, paused, now);
    let built_row = finished_built(r, spent.built);
    if let Some(b) = built_row {
        all[0] = all[0]
            .clone()
            .ended_session(&b.sid, b.source.is_agy(), b.live.clone());
    }
    let stop = paused.unwrap_or(now);
    if let (StageName::Check, Some(f)) = (r.stage, &r.failed) {
        let what = if f.what.is_empty() {
            "check"
        } else {
            f.what.as_str()
        };
        let waited = minutes(Some(f.at), None, stop, 0).unwrap_or(0);
        let since = hours_minutes(waited.to_f64().unwrap_or_default());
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
    let (size, kind) = (
        r.size.map_or("", Size::word),
        r.kind.as_ref().map_or("", Kind::word),
    );
    let plan = plan_of(kept, tools, r, sessions, lines).filter(|_| r.size != Some(Size::S));
    let planning = matches!(plan, Some(Plan::Running { .. }));
    if let Some(plan) = plan {
        if planning {
            all[0] = stages::waits_plan(all[0].weight);
        }
        let expected = buildcosts::plan_minutes(kept, tools, size);
        let now = now.to_zoned(TimeZone::system());
        all.insert(0, stages::plan_stage(plan, expected, &now));
    }
    let began = r.since.map_or(String::new(), hm);
    let file = queued(kept, tools, &r.item);
    let tip = if matches!(r.stage, StageName::Build | StageName::Check) {
        partsrow::tip_of(tools, "tools")
    } else {
        String::new()
    };
    let where_at = partsrow::Where {
        repo: &tools.join(".."),
        plans: &DevHome::of(tools).join("state/plans"),
        lane: "tools",
        tip: &tip,
        checks: r.stage == StageName::Check,
    };
    let in_hand = if r.stage == StageName::Build && !planning {
        began.as_str()
    } else {
        ""
    };
    let parts = file.as_ref().and_then(|(id, md, _)| {
        where_at.read(
            kept,
            &PartsItem {
                id,
                md,
                title: &r.item,
            },
            lines,
            in_hand,
            now,
        )
    });
    let source = if r.stage == StageName::Build {
        super::flight::building_source(sessions, "tools")
    } else {
        built_row.map(|b| b.source)
    };
    let claude_sub = source.is_none_or(|s| s == super::sources::Step::Subscription);
    let estimate = source.and_then(|s| {
        super::flight::step_estimate(built_row, spent.items, spent.built, s, size, kind)
    });
    Ok(InFlight::Item(Box::new(Flight {
        item: r.item.clone(),
        commit: String::new(),
        pushed: None,
        size: r.size,
        kind: r.kind.clone(),
        units: claude_sub
            .then(|| units(r, sessions, spent.built))
            .flatten(),
        usual: spent
            .estimate(super::sources::Step::Subscription, size, kind, ("", ""))
            .filter(|_| r.by == By::Runner && claude_sub),
        stages: all,
        since: began,
        by: Some(r.by),
        release_eta: String::new(),
        priority: file.as_ref().map_or(Priority::default(), |(id, _, own)| {
            priorityneeds::level_of(&priorityneeds::lifted(kept, tools), id, *own)
        }),
        check_logs: Some(r.branch.trim_start_matches("tools/"))
            .filter(|b| !b.is_empty())
            .map(|b| ("check".to_string(), format!("sessions/tools-check-{b}.log")))
            .into_iter()
            .collect(),
        parts,
        step: last_step(r, sessions, stop),
        earlier: String::new(),
        source,
        estimate,
    })))
}
