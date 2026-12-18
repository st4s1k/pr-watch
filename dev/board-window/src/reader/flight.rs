use super::buildcosts::{self, Built};
use super::building::{self, Building, Session};
use super::estimate::{CostUnit, Estimate};
use super::fold::Fold;
use super::hang::{self, Note, Step};
use super::holds::Holds;
use super::itemcosts::{self, Costs};
use super::items::{self, dots_off, Kind, Priority, Size};
use super::lanes::{is_start, since_resume, stamp_at, start_item};
use super::laststep::LastStep;
use super::parts;
use super::partsrow::{self, PartsItem, PartsRow, Where};
use super::planstep::{self, Plan};
use super::priorityneeds;
use super::procs::{self, Proc};
use super::runner::{self, Runner};
use super::sessions::{Cost, Sessions};
use super::ship::ShipTimes;
use super::shipped::{own_suites, shipped};
use super::shipping::{Ship, StageState, CHECKED, ITEM_CHANGED};
use super::stages::{self, Stage, StageName};
use super::when::When;
use super::Kept;
use crate::cmds::devhome::DevHome;
use crate::cmds::lanemark::LaneMark;
use crate::control::worker::LaneWorker;
use crate::ship::cargo::Cargo;
use crate::standing::{self, Standing, Verdict};
use crate::Error;
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};
use num_traits::ToPrimitive;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::Path;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub enum By {
    Runner,
    Hand,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Flight {
    pub item: String,
    pub commit: String,
    pub pushed: Option<String>,
    pub size: Option<Size>,
    pub kind: Option<Kind>,
    pub units: Option<f64>,
    pub usual: Option<f64>,
    pub stages: Vec<Stage>,
    pub since: String,
    pub by: Option<By>,
    #[serde(default)]
    pub release_eta: String,
    #[serde(default)]
    pub priority: Priority,
    #[serde(default)]
    pub check_logs: Vec<(String, String)>,
    #[serde(default)]
    pub parts: Option<PartsRow>,
    #[serde(default)]
    pub step: Option<LastStep>,
    #[serde(default)]
    pub earlier: String,
    #[serde(default)]
    pub source: Option<super::sources::Step>,
    #[serde(default)]
    pub estimate: Option<Estimate>,
}

pub(super) fn ship_logs(commit: &str) -> Vec<(String, String)> {
    let steps = [
        ("scripts", "syntax"),
        ("docs", "docs"),
        ("cargo tests", "cargo"),
        ("changed files' tests", "tests"),
    ];
    steps
        .iter()
        .filter(|_| !commit.is_empty())
        .map(|(step, file)| (step.to_string(), format!("sessions/{file}-{commit}.log")))
        .collect()
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub enum InFlight {
    Item(Box<Flight>),
    Released {
        version: String,
        at: Option<String>,
    },
    Shipped {
        item: String,
        commit: String,
        at: String,
        release: String,
        parts: Option<Box<PartsRow>>,
    },
    Nothing,
}

impl InFlight {
    pub fn item(&self) -> Option<&Flight> {
        match self {
            InFlight::Item(f) => Some(f),
            _ => None,
        }
    }
}

pub(super) struct Row {
    pub(super) key: &'static str,
    pub(super) folder: &'static str,
    pub(super) how: &'static str,
    pub(super) dog: &'static str,
    pub(super) own: &'static str,
}

const ROWS: [Row; 4] = [
    Row {
        key: "queue",
        folder: "app",
        how: "runner",
        dog: "the runner",
        own: "",
    },
    Row {
        key: "bugs",
        folder: "bugs",
        how: "bugs",
        dog: "the bug runner",
        own: "bugs",
    },
    Row {
        key: "testfix",
        folder: "tests",
        how: "testfix",
        dog: "the tests runner",
        own: "testfix",
    },
    Row {
        key: "refactor",
        folder: "refactor",
        how: "refactor",
        dog: "the Refactor runner",
        own: "refactor",
    },
];

fn rows(runners: &[(&'static str, Result<Runner, Error>)]) -> Vec<Row> {
    let mut all: Vec<Row> = ROWS.into();
    for (key, _) in runners {
        let Some(LaneWorker { row: lane, n }) = LaneWorker::of_key(key) else {
            continue;
        };
        let Some(base) = ROWS.iter().find(|r| r.key == lane.1) else {
            continue;
        };
        all.push(Row {
            key,
            folder: base.folder,
            how: base.how,
            dog: LaneWorker::kept(LaneWorker::name(base.dog, n)),
            own: key,
        });
    }
    all
}

pub struct Inputs<'a> {
    pub tools: &'a Path,
    pub test_dir: &'a Path,
    pub runners: &'a [(&'static str, Result<Runner, Error>)],
    pub apart: &'a [(&'static str, Vec<String>)],
    pub log: &'a [String],
    pub table: &'a [Proc],
    pub panes: &'a [(String, String)],
    pub sessions: &'a Sessions,
    pub held: &'a Holds,
    pub built: &'a [Built],
    pub items: &'a Costs,
    pub usual: &'a [(&'static str, Option<f64>)],
    pub watchdog: &'a Result<bool, String>,
}

pub(super) struct Ctx<'a> {
    pub(super) row: &'a Row,
    pub(super) with: &'a Inputs<'a>,
    pub(super) runner: &'a Runner,
    pub(super) lines: &'a [String],
    pub(super) now: Timestamp,
    pub(super) held: bool,
    pub(super) theirs: bool,
    pub(super) cargo: bool,
    pub(super) waited: Option<Timestamp>,
    pub(super) asleep: Vec<Note>,
    pub(super) lifted: &'a [(String, Priority)],
    pub(super) standing: Option<Standing>,
    pub(super) ship_standing: Option<Standing>,
}

impl Ctx<'_> {
    fn steps(&self) -> HashMap<String, Option<Timestamp>> {
        let mut by: HashMap<String, Option<Timestamp>> = HashMap::new();
        for s in self
            .with
            .sessions
            .runner
            .iter()
            .filter(|s| s.lane == self.row.own)
        {
            let at = by.get(&s.label).copied().flatten();
            by.insert(
                s.label.clone(),
                hang::newest(at, hang::last_step(&s.step, self.now)),
            );
        }
        by
    }

    fn watchdog_words(&self) -> &'static str {
        match self.with.watchdog {
            Err(_) => "the watchdog is not known",
            Ok(false) => "the watchdog is not running",
            Ok(true) if hang::gave_up(self.with.log, self.row.dog) => "the watchdog gave up",
            Ok(true) => "the watchdog is on it",
        }
    }

    fn pid_alive(&self, pid: i32) -> bool {
        pid <= 0 || self.with.table.iter().any(|p| p.pid == pid.to_string())
    }

    fn judge_standing(
        &self,
        s: &Standing,
        usuals: &hang::Usual,
        extra_life: Option<Timestamp>,
        fallback_stage: StageName,
    ) -> Option<(StageName, f64, f64)> {
        let step_time = s
            .stage
            .session_label()
            .and_then(|label| self.steps().get(label).copied().flatten());
        let life = hang::newest(
            hang::newest(hang::last_at(self.lines), step_time),
            extra_life,
        );
        match s.judge(usuals, &self.asleep, life, self.pid_alive(s.pid), self.now) {
            Verdict::Stuck { minutes, usual } => Some((
                s.stage.board_stage().unwrap_or(fallback_stage),
                minutes,
                usual,
            )),
            Verdict::Runs | Verdict::Waits | Verdict::Stopped => None,
        }
    }

    pub(super) fn stuck_ship(&self, u: &hang::Usual, ship: &Ship) -> Option<(StageName, f64, f64)> {
        let ship_start = ship.secs.map(|s| hang::since(self.now, s));
        if let Some(s) = Standing::usable(self.ship_standing.as_ref(), ship_start) {
            return self.judge_standing(s, u, self.waited, StageName::Check);
        }
        let r = hang::ship_stage(self.lines, hang::since(self.now, ship.secs?), u)?;
        let life = hang::newest(
            hang::last_at(self.lines),
            r.session
                .and_then(|s| self.steps().get(s).copied().flatten()),
        );
        let life = hang::newest(life, self.waited);
        if hang::waits(&r, self.held, self.theirs, self.cargo)
            || !hang::stuck(self.now, r.since, life, r.usual, &self.asleep)
        {
            return None;
        }
        let name = match r.step {
            Step::Check | Step::Tests => StageName::Check,
            Step::Push => StageName::Push,
            Step::Release => StageName::Release,
        };
        Some((name, hang::awake(r.since, self.now, &self.asleep), r.usual))
    }

    pub(super) fn stuck_build(
        &self,
        name: StageName,
        expected: f64,
    ) -> Option<(StageName, f64, f64)> {
        if let Some(s) =
            Standing::usable(self.standing.as_ref(), standing::runner_start(self.lines))
        {
            let usuals = hang::Usual {
                plan: expected,
                build: expected,
                review: expected,
                ..hang::Usual::default()
            };
            return self.judge_standing(s, &usuals, None, name);
        }
        let since = stamp_at(self.lines.iter().rfind(|l| is_start(l))?).filter(|_| !self.held)?;
        let life = hang::newest(
            hang::last_at(self.lines),
            self.steps()
                .get(&name.word().to_lowercase())
                .copied()
                .flatten(),
        );
        hang::stuck(self.now, since, life, expected, &self.asleep)
            .then(|| (name, hang::awake(since, self.now, &self.asleep), expected))
    }

    pub(super) fn mark(&self, stages: &mut [Stage], stuck: Option<(StageName, f64, f64)>) {
        mark_stage(stages, stuck, self.watchdog_words());
    }
}

fn mark_stage(stages: &mut [Stage], stuck: Option<(StageName, f64, f64)>, watchdog: &str) {
    let Some((name, ran, usual)) = stuck else {
        return;
    };
    let Some(at) = stages
        .iter()
        .position(|s| s.name == name && s.state != StageState::Done)
    else {
        return;
    };
    if stages[at].state == StageState::Waits
        && stages[..at].iter().any(|s| s.state == StageState::Running)
    {
        return;
    }
    stages[at] = stages[at].clone().stuck(ran, usual, watchdog);
}

pub(super) fn hm(at: Timestamp) -> String {
    at.to_zoned(TimeZone::system())
        .strftime("%H:%M")
        .to_string()
}

pub fn read(
    kept: &mut Kept,
    with: &Inputs,
    now: Timestamp,
) -> Vec<(&'static str, Result<InFlight, Error>)> {
    let keys: Vec<&str> = with.runners.iter().map(|(k, _)| *k).collect();
    let trees = runner::trees(with.table, with.panes, &keys);
    let lock = kept
        .read(&DevHome::of(with.tools).join("state/.ship.lock/pid"))
        .unwrap_or_default()
        .trim()
        .to_string();
    let train_lock = kept
        .read(&DevHome::of(with.tools).join("state/.train.lock/pid"))
        .unwrap_or_default()
        .trim()
        .to_string();
    let home = std::env::var_os("HOME").map(|h| std::path::Path::new(&h).join(".cargo"));
    let cargo_lock = home
        .map(|home| Cargo::holders(&home, &mut |path| kept.read(path)))
        .unwrap_or_default();
    let lifted = priorityneeds::lifted(kept, with.tools);
    let asleep = hang::notes(
        &kept
            .read(&DevHome::of(with.tools).join("state/.mac-sleep"))
            .unwrap_or_default(),
    );
    let none = HashSet::new();
    let mut out = vec![];
    for row in &rows(with.runners) {
        let Some(runner) = with
            .runners
            .iter()
            .find(|(k, _)| *k == row.key)
            .and_then(|(_, r)| r.as_ref().ok())
        else {
            continue;
        };
        let lines = with
            .apart
            .iter()
            .find(|(k, _)| *k == row.key)
            .map_or(&[][..], |(_, l)| l.as_slice());
        let held = with.held.pause.is_some()
            || with
                .held
                .lanes
                .contains_key(LaneWorker::of_key(row.key).map_or(row.key, |b| b.row.1));
        let own = keys
            .iter()
            .position(|k| *k == row.key)
            .map_or(&none, |i| &trees[i]);
        let theirs = procs::holds_elsewhere(with.table, own, &lock)
            || procs::holds_elsewhere(with.table, own, &train_lock);
        let cargo = cargo_lock
            .iter()
            .any(|pid| procs::holds_elsewhere(with.table, own, pid));
        let state = DevHome::of(with.tools).join("state");
        let waited = kept
            .json(&state.join(LaneMark::file_name(&state, row.key)))
            .and_then(|marks| hang::waited_at(marks.get("waited")?.as_str()?));
        let standing = Standing::read(&state.join(Standing::worker_file(row.key)));
        let ship_standing = Standing::read(&state.join(Standing::ship_file(row.key)));
        let c = Ctx {
            row,
            with,
            runner,
            lines,
            now,
            held,
            theirs,
            cargo,
            waited,
            asleep: asleep.clone(),
            lifted: &lifted,
            standing,
            ship_standing,
        };
        out.push((row.key, lane(kept, &c)));
    }
    out
}

pub fn unread(flights: &[(&'static str, Result<InFlight, Error>)]) -> Vec<String> {
    flights
        .iter()
        .filter_map(|(key, f)| {
            Some(format!(
                "In flight: {}: {}",
                super::done::name(key),
                f.as_ref().err()?
            ))
        })
        .collect()
}

fn went_on(c: &Ctx, s: &Ship) -> bool {
    let Some(checked) = c.lines.iter().rposition(|l| CHECKED.is_match(l)) else {
        return false;
    };
    let after = &c.lines[checked..];
    let changed = format!("  {} not pushed: {ITEM_CHANGED}", s.commit);
    s.secs.is_none()
        && s.cut.is_none()
        && after.iter().any(|l| is_start(l))
        && (s.push == StageState::Done || after.iter().any(|l| l.contains(&changed)))
}

fn tries_since_push(lines: &[String], item: &str) -> usize {
    let (mut tries, mut mine) = (0, false);
    for line in lines {
        if is_start(line) {
            mine = items::same_title(&start_item(line), item);
            tries += usize::from(mine);
        } else if mine && ShipTimes::pushed_sha(line).is_some() {
            tries = 0;
        }
    }
    tries
}

fn earlier_try(c: &Ctx, item: &str) -> String {
    let Some(s) = c.runner.ship.as_ref().filter(|s| {
        s.push != StageState::Done && went_on(c, s) && parts::same_item(&s.title, item)
    }) else {
        return String::new();
    };
    format!(
        "try {}: {} not pushed: {ITEM_CHANGED}",
        tries_since_push(c.lines, item).saturating_sub(1).max(1),
        s.commit
    )
}

fn lane(kept: &mut Kept, c: &Ctx) -> Result<InFlight, Error> {
    let u = hang::usuals(c.lines, c.with.log);
    let ship = c.runner.ship.as_ref();
    let (testing, rerun) = if c.row.key == "queue" {
        own_suites(c)?
    } else {
        (None, None)
    };
    let waits_only = |s: &Ship| s.push == StageState::Done && s.secs.is_none() && s.cut.is_none();
    let released_elsewhere = |s: &Ship| {
        s.push == StageState::Done
            && s.release == StageState::Waits
            && s.cut.is_none()
            && !s.parked
            && !s.nothing
    };
    let finishing = ship.is_some_and(|s| {
        !s.parked
            && !went_on(c, s)
            && !released_elsewhere(s)
            && (s.shipping() || s.nothing)
            && (c.runner.building.is_none() || !waits_only(s))
    });
    if testing.is_some() || (ship.is_some() && (rerun.is_some() || finishing)) {
        return shipped(kept, c, &u, ship, testing.as_ref(), rerun.as_ref())
            .map(Box::new)
            .map(InFlight::Item);
    }
    if let Some(b) = &c.runner.building {
        return Ok(InFlight::Item(Box::new(building(kept, c, &u, b))));
    }
    if let Some((item, start, next)) = building::held_item(c.lines).filter(|_| c.runner.held()) {
        let b = building::since(item, Some(start), c.now);
        let mut flight = building(kept, c, &u, &b);
        for stage in flight
            .stages
            .iter_mut()
            .filter(|s| s.name == StageName::Build)
        {
            *stage = stages::held_by_mac(stage, &next);
        }
        return Ok(InFlight::Item(Box::new(flight)));
    }
    if let Some(s) = ship.filter(|s| released_elsewhere(s)) {
        return shipped_item(kept, c, &u, s);
    }
    Ok(match ship.filter(|s| s.release == StageState::Done) {
        Some(s) => InFlight::Released {
            version: s.version.clone(),
            at: released_at(c.with.log, &s.version, c.now),
        },
        None => InFlight::Nothing,
    })
}

fn shipped_item(kept: &mut Kept, c: &Ctx, u: &hang::Usual, s: &Ship) -> Result<InFlight, Error> {
    let f = shipped(kept, c, u, Some(s), None, None)?;
    let at = f
        .stages
        .iter()
        .find(|stage| stage.name == StageName::Push)
        .map_or(String::new(), |stage| stage.value.clone());
    Ok(InFlight::Shipped {
        item: dots_off(&s.title),
        commit: s.pushed.iter().flat_map(|p| p.chars()).take(7).collect(),
        at,
        release: stages::released_by(s.later).into(),
        parts: f.parts.map(Box::new),
    })
}

fn released_at(log: &[String], version: &str, now: Timestamp) -> Option<String> {
    let line = log.iter().rev().find(|l| {
        l.split("  released ")
            .nth(1)
            .and_then(|r| r.split_whitespace().next())
            == Some(version)
    })?;
    Some(When::said(
        stamp_at(line)?,
        &now.to_zoned(TimeZone::system()),
    ))
}

#[derive(Default)]
pub(super) struct ItemFile {
    pub id: String,
    pub size: Option<Size>,
    pub kind: Option<Kind>,
    pub raw: String,
    pub md: Vec<String>,
    pub priority: Priority,
}

pub(super) fn item_file(kept: &mut Kept, c: &Ctx, title: &str) -> ItemFile {
    let queue = DevHome::of(c.with.tools).join("queue");
    for sub in [c.row.folder.to_string(), format!("done/{}", c.row.folder)] {
        let found = items::fields_in(kept, &queue, &sub)
            .rows
            .into_iter()
            .find(|(i, _, _)| super::queue::matches_in_flight(title, &i.title));
        if let Some((i, _, _)) = found {
            let raw = i.read_md(|rel| kept.read(&queue.join(rel)));
            let md = parts::split_parts(&raw);
            let priority = priorityneeds::level_of(c.lifted, &i.id, i.priority());
            return ItemFile {
                id: i.id,
                size: Some(i.size),
                kind: Some(i.kind),
                raw,
                md,
                priority,
            };
        }
    }
    ItemFile::default()
}

pub(super) fn units(c: &Ctx, building: Option<&Building>, commit: &str, item: &str) -> Option<f64> {
    if let Some(b) = building {
        return match b.cost {
            Ok(Cost::Units(u)) => Some(u),
            _ => None,
        };
    }
    finished(c, commit, item)
        .filter(|b| b.source == super::sources::Step::Subscription)
        .map(|b| b.units)
}

pub(super) fn finished<'a>(c: &Ctx<'a>, commit: &str, item: &str) -> Option<&'a Built> {
    let mine = c.with.built.iter().rev().filter(|b| b.lane == c.row.how);
    let titled = |b: &Built| {
        b.ready
            .split_once(' ')
            .is_some_and(|(_, t)| items::same_title(t, item))
    };
    mine.clone()
        .find(|b| !commit.is_empty() && b.ready.starts_with(commit))
        .or_else(|| mine.clone().find(|b| titled(b)))
}

pub(super) fn building_source(sessions: &Sessions, own: &str) -> Option<super::sources::Step> {
    let s = sessions
        .runner
        .iter()
        .find(|s| s.lane == own && matches!(s.label.as_str(), "build" | "review" | "plan"))?;
    let on = s.runs_on.as_ref().ok()?;
    Some(match on.on {
        super::sessions::On::Cloud => super::sources::Step::Subscription,
        super::sessions::On::Claude => on
            .step
            .as_deref()
            .and_then(super::sources::Step::parse)
            .unwrap_or(super::sources::Step::Subscription),
        super::sessions::On::Antigravity => on
            .step
            .as_deref()
            .and_then(super::sources::Step::parse)
            .unwrap_or_else(|| {
                super::sources::Step::Agy(
                    super::sources::Pool::of_model(&on.model)
                        .unwrap_or(super::sources::Pool::Gemini),
                    super::sources::Way::Subscription,
                )
            }),
    })
}

pub(super) fn step_estimate(
    built: Option<&Built>,
    items: &Costs,
    all_built: &[Built],
    source: super::sources::Step,
    size: &str,
    kind: &str,
) -> Option<Estimate> {
    if source == super::sources::Step::Subscription {
        return None;
    }
    if source.is_api() {
        let value = built
            .and_then(|b| b.usd.filter(|u| *u > 0.0))
            .or_else(|| itemcosts::estimate_usd(items, all_built, source, size, kind, ("", "")));
        return Some(Estimate {
            source,
            unit: CostUnit::Dollars,
            value,
            has_fallback: false,
        });
    }
    if let Some(pct) = built
        .and_then(|b| b.quota_pct)
        .or_else(|| itemcosts::estimate_quota_pct(items, all_built, source, size, kind, ("", "")))
    {
        return Some(Estimate {
            source,
            unit: CostUnit::QuotaPct,
            value: Some(pct),
            has_fallback: false,
        });
    }
    let tokens = built
        .map(|b| b.units)
        .filter(|u| *u > 0.0)
        .or_else(|| itemcosts::estimate(items, all_built, source, size, kind, ("", "")));
    Some(Estimate {
        source,
        unit: CostUnit::Tokens,
        value: tokens,
        has_fallback: false,
    })
}

fn building(kept: &mut Kept, c: &Ctx, u: &hang::Usual, b: &Building) -> Flight {
    let item = dots_off(&b.item);
    let ItemFile {
        id,
        size,
        kind,
        raw,
        md: parts,
        priority,
    } = item_file(kept, c, &item);
    let sized = (
        size.map_or("", Size::word),
        kind.as_ref().map_or("", Kind::word),
    );
    let usual_build = c
        .with
        .usual
        .iter()
        .find(|(k, _)| *k == c.row.key)
        .and_then(|(_, m)| *m);
    let expected = buildcosts::minutes_of(c.with.built, sized.0, sized.1)
        .or(usual_build)
        .filter(|m| *m != 0.0)
        .unwrap_or(30.0);
    let began = since_resume(c.lines, c.row.key == "queue", c.with.log)
        .unwrap_or_else(|| hang::since(c.now, b.seconds));
    let now = c.now.to_zoned(TimeZone::system());
    let plan_expected = buildcosts::plan_minutes(kept, c.with.tools, sized.0);
    let (plan, build, left, marked) = match b.stage {
        Session::Plan => {
            let session = c.with.sessions.runner.iter().find(|s| s.pid == b.pid);
            let plan = Plan::running(session, b.minutes, b.seconds);
            let left = (plan_expected - b.minutes.to_f64().unwrap_or_default()).max(0.0) + expected;
            let marked = (StageName::Plan, plan_expected);
            (Some(plan), stages::waits_plan(expected), left, marked)
        }
        Session::Build => {
            let plan = planstep::seen(kept, c.with.tools, c.lines, c.row.folder, &item)
                .filter(|_| size != Some(Size::S));
            let left = (expected - b.minutes.to_f64().unwrap_or_default()).max(0.0);
            let ready = hm(c.now + SignedDuration::from_secs_f64(left * 60.0));
            let build = stages::building(b.minutes, b.seconds, expected, &ready);
            (plan, build, left, (StageName::Build, expected))
        }
    };
    let tip = partsrow::tip_of(c.with.tools, c.row.key);
    let at = Where {
        repo: &c.with.tools.join(".."),
        plans: &DevHome::of(c.with.tools).join("state/plans"),
        lane: c.row.folder,
        tip: &tip,
        checks: false,
    };
    let in_hand = if b.stage == Session::Build {
        hm(began)
    } else {
        String::new()
    };
    let row = if id.is_empty() {
        None
    } else {
        at.read(
            kept,
            &PartsItem {
                id: &id,
                md: &raw,
                title: &item,
            },
            c.lines,
            &in_hand,
            c.now,
        )
    };
    let mut all: Vec<Stage> = plan
        .map(|p| stages::plan_stage(p, plan_expected, &now))
        .into_iter()
        .collect();
    all.push(build);
    all.extend(stages::to_come(u.push, u.release));
    c.mark(&mut all, c.stuck_build(marked.0, marked.1));
    let source = building_source(c.with.sessions, c.row.own);
    let claude_sub = source.is_none_or(|s| s == super::sources::Step::Subscription);
    let estimate =
        source.and_then(|s| step_estimate(None, c.with.items, c.with.built, s, sized.0, sized.1));
    Flight {
        item: Fold {
            title: &item,
            parts: &parts,
        }
        .building(c.lines)
        .unwrap_or_else(|| parts::running(&item, &raw)),
        commit: String::new(),
        pushed: None,
        size,
        kind: kind.clone(),
        units: claude_sub.then(|| units(c, Some(b), "", &item)).flatten(),
        usual: claude_sub
            .then(|| {
                itemcosts::estimate(
                    c.with.items,
                    c.with.built,
                    super::sources::Step::Subscription,
                    sized.0,
                    sized.1,
                    ("", ""),
                )
            })
            .flatten(),
        stages: all,
        since: hm(began),
        by: None,
        release_eta: hm(c.now + SignedDuration::from_secs_f64((left + u.push + u.release) * 60.0)),
        priority,
        check_logs: vec![],
        parts: row,
        step: None,
        earlier: earlier_try(c, &item),
        source,
        estimate,
    }
}

#[cfg(test)]
#[path = "tests/flight.rs"]
mod tests;
