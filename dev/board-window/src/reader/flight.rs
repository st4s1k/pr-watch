// A runner lane's In flight (the read in Rust, part 7): the item furthest along as four stages, Build, Check, Push and Release,
// each waiting, running, done, failed or held, with its number, its words and its weight on the journey bar; else the item being
// built; else the last release, or nothing. For the Features, Bugs, Tests and Refactor lanes (the Tools lane's is tools.rs). A stage
// that is stuck says so (hang.rs). A state the window has no word for, or a git call that fails, is that lane's error, shown red
// and counted in the header: never a guess. Rust only.
use super::buildcosts::{self, Built};
use super::building::{Building, Session};
use super::fold::Fold;
use super::hang::{self, Note, Step};
use super::holds::Holds;
use super::items::{self, dots_off, Kind, Size};
use super::lanes::stamp_at;
use super::laststep::LastStep;
use super::parts;
use super::partsrow::{self, PartsRow, Where};
use super::procs::{self, Proc};
use super::runner::{self, Runner};
use super::sessions::{Cost, Sessions};
use super::shipped::{own_suites, shipped};
use super::shipping::{Ship, StageState};
use super::stages::{self, Stage, StageName};
use super::vipneeds;
use super::when::When;
use super::Kept;
use crate::cmds::devhome::DevHome;
use crate::control::builder::LaneBuilder;
use crate::ship::cargo::Cargo;
use crate::Error;
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::Path;

/// Who builds the item in flight: its runner, or you by hand (the Tools lane's)
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub enum By {
    Runner,
    Hand,
}

/// The item in flight: its title (with its part), commit, size, kind, what its build cost on its own and what a build like it
/// usually costs (M units; none: not known yet), its stages and, while it builds, since when
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Flight {
    pub item: String,
    pub commit: String,
    /// The commit as pushed, once it is on GitHub: the card links its page
    pub pushed: Option<String>,
    pub size: Option<Size>,
    pub kind: Option<Kind>,
    pub units: Option<f64>,
    pub usual: Option<f64>,
    pub stages: Vec<Stage>,
    /// "HH:MM" the build began; "" while it does not build
    pub since: String,
    /// The Tools lane's: who builds it
    pub by: Option<By>,
    /// "HH:MM": when its release is expected ("" when not known)
    #[serde(default)]
    pub release_eta: String,
    /// The item is VIP (a mark lifts its id, vipneeds.rs): the card draws its pill and a violet bar
    #[serde(default)]
    pub vip: bool,
    /// The logs of the check, each a step's word and its path under the tools folder: the Check opens them (checklog.rs)
    #[serde(default)]
    pub check_logs: Vec<(String, String)>,
    /// The Parts row of an item built in parts (partsrow.rs)
    #[serde(default)]
    pub parts: Option<PartsRow>,
    /// The Tools lane's: its build session's last step, the line under Build (laststep.rs)
    #[serde(default)]
    pub step: Option<LastStep>,
}

/// The logs a lane's check writes for the commit `commit` (7 letters), in the order its steps run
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

/// What a lane has in flight: an item, the last release (nothing else is on its way), or nothing
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub enum InFlight {
    Item(Box<Flight>),
    Released { version: String, at: Option<String> },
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

/// A lane of the four, or a builder 2 or more of one: its key in the read, its queue folder, the lane a build's .how names, how
/// the watchdog names it and its sessions' lane ("" for the feature runner)
pub(super) struct Row {
    pub(super) key: &'static str,
    pub(super) folder: &'static str,
    pub(super) how: &'static str,
    pub(super) dog: &'static str,
    pub(super) own: &'static str,
}

/// The four lanes; the builders 2..n follow them (`rows`)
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

/// The four, then one row for each runner key that is a builder 2 or more: its lane's folder and how, its own key
fn rows(runners: &[(&'static str, Result<Runner, Error>)]) -> Vec<Row> {
    let mut all: Vec<Row> = ROWS.into();
    for (key, _) in runners {
        let Some(LaneBuilder { row: lane, n }) = LaneBuilder::of_key(key) else {
            continue;
        };
        let Some(base) = ROWS.iter().find(|r| r.key == lane.1) else {
            continue;
        };
        all.push(Row {
            key,
            folder: base.folder,
            how: base.how,
            dog: LaneBuilder::kept(LaneBuilder::name(base.dog, n)),
            own: key,
        });
    }
    all
}

/// What the read of the lanes' In flight is made from: the runners as read, each runner's own lines and the whole log, the
/// process table and tmux panes, the sessions, the holds, the builds that finished, each runner's usual build and the watchdog
pub struct Inputs<'a> {
    pub tools: &'a Path,
    /// The test checkout (the work folder's test): where an item's own suite runs
    pub test_dir: &'a Path,
    pub runners: &'a [(&'static str, Result<Runner, Error>)],
    pub apart: &'a [(&'static str, Vec<String>)],
    pub log: &'a [String],
    pub table: &'a [Proc],
    pub panes: &'a [(String, String)],
    pub sessions: &'a Sessions,
    pub held: &'a Holds,
    pub built: &'a [Built],
    pub usual: &'a [(&'static str, Option<f64>)],
    /// Whether the watchdog runs, or why that is not known
    pub watchdog: &'a Result<bool, String>,
}

/// One lane being read
pub(super) struct Ctx<'a> {
    pub(super) row: &'a Row,
    pub(super) with: &'a Inputs<'a>,
    pub(super) runner: &'a Runner,
    pub(super) lines: &'a [String],
    pub(super) now: Timestamp,
    /// Its Claude sessions are held (a pause)
    pub(super) held: bool,
    /// A process outside this lane's tree holds the ship lock
    pub(super) theirs: bool,
    /// A process outside this lane's tree holds the cargo tests lock
    pub(super) cargo: bool,
    pub(super) asleep: Vec<Note>,
    /// The ids the VIP marks lift (vipneeds.rs)
    pub(super) vip: &'a [String],
}

// The stage of an item in flight that is stuck, and what the card says of it (the read in Rust, part 7): the rule is hang.rs's;
// here are the signs of life of the lane (its sessions' newest steps), the stage the ship or the build is in, and the words
// the watchdog's state gives. It was devboard/hooks/reader/stuckstage.ts.
impl Ctx<'_> {
    /// This lane's runner sessions' newest step, by label (build, fix, rebase, triage): a build that reviews its diff, a new step
    /// every minute, is no hang, though its lane writes no line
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

    /// What the watchdog does about a stuck stage
    fn watchdog_words(&self) -> &'static str {
        match self.with.watchdog {
            Err(_) => "the watchdog is not known",
            Ok(false) => "the watchdog is not running",
            Ok(true) if hang::gave_up(self.with.log, self.row.dog) => "the watchdog gave up",
            Ok(true) => "the watchdog is on it",
        }
    }

    /// The stage that is stuck now, if one is: its name, how long it ran awake and its usual minutes
    pub(super) fn stuck_ship(&self, u: &hang::Usual, ship: &Ship) -> Option<(StageName, f64, f64)> {
        let r = hang::ship_stage(self.lines, hang::since(self.now, ship.secs?), u)?;
        let life = hang::newest(
            hang::last_at(self.lines),
            r.session
                .and_then(|s| self.steps().get(s).copied().flatten()),
        );
        if hang::waits(&r, self.held, self.theirs, self.cargo)
            || !hang::stuck(self.now, r.since, life, r.usual, &self.asleep)
        {
            return None;
        }
        let name = match r.step {
            Step::Check | Step::Tests => StageName::Check, // the changed files' tests are part of the Check
            Step::Push => StageName::Push,
            Step::Release => StageName::Release,
        };
        Some((name, hang::awake(r.since, self.now, &self.asleep), r.usual))
    }

    /// The Build is stuck: it began at the last "start:" line, past its usual time with no sign of life
    pub(super) fn stuck_build(&self, expected: f64) -> Option<(StageName, f64, f64)> {
        let since = stamp_at(self.lines.iter().rfind(|l| l.contains(" start: "))?)
            .filter(|_| !self.held)?;
        let life = hang::newest(
            hang::last_at(self.lines),
            self.steps().get("build").copied().flatten(),
        );
        hang::stuck(self.now, since, life, expected, &self.asleep).then(|| {
            (
                StageName::Build,
                hang::awake(since, self.now, &self.asleep),
                expected,
            )
        })
    }

    /// Marks the stuck stage (the first of its name that is not done)
    pub(super) fn mark(&self, stages: &mut [Stage], stuck: Option<(StageName, f64, f64)>) {
        let Some((name, ran, usual)) = stuck else {
            return;
        };
        if let Some(s) = stages
            .iter_mut()
            .find(|s| s.name == name && s.state != StageState::Done)
        {
            *s = s.clone().stuck(ran, usual, self.watchdog_words());
        }
    }
}

/// "HH:MM" of a moment, this Mac's time
pub(super) fn hm(at: Timestamp) -> String {
    at.to_zoned(TimeZone::system())
        .strftime("%H:%M")
        .to_string()
}

/// The In flight of the Features, Bugs, Tests and Refactor lanes, keyed as the read keys its lanes; a lane whose runner could not be
/// read has none (its card says why)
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
    let home = std::env::var_os("HOME").map(|h| std::path::Path::new(&h).join(".cargo"));
    let cargo_lock = home
        .map(|home| Cargo::holders(&home, &mut |path| kept.read(path)))
        .unwrap_or_default();
    let vip = vipneeds::lifted(kept, with.tools);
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
                .contains_key(LaneBuilder::of_key(row.key).map_or(row.key, |b| b.row.1));
        let own = keys
            .iter()
            .position(|k| *k == row.key)
            .map_or(&none, |i| &trees[i]);
        let theirs = procs::holds_elsewhere(with.table, own, &lock);
        let cargo = cargo_lock
            .iter()
            .any(|pid| procs::holds_elsewhere(with.table, own, pid));
        let c = Ctx {
            row,
            with,
            runner,
            lines,
            now,
            held,
            theirs,
            cargo,
            asleep: asleep.clone(),
            vip: &vip,
        };
        out.push((row.key, lane(kept, &c)));
    }
    out
}

/// The lines for the header's "N not read": each lane's In flight that could not be made, with its reason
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

fn lane(kept: &mut Kept, c: &Ctx) -> Result<InFlight, Error> {
    let u = hang::usuals(c.lines, c.with.log);
    let ship = c.runner.ship.as_ref();
    let (testing, rerun) = if c.row.key == "queue" {
        own_suites(c)?
    } else {
        (None, None)
    };
    // A pushed item that only waits for its release is a line, not the flight, once the lane builds a newer one
    let waits_only = |s: &super::shipping::Ship| {
        s.push == StageState::Done && s.secs.is_none() && s.cut.is_none()
    };
    let finishing = ship.is_some_and(|s| {
        !s.parked && (s.shipping() || s.nothing) && !(c.runner.building.is_some() && waits_only(s))
    });
    if testing.is_some() || (ship.is_some() && (rerun.is_some() || finishing)) {
        return shipped(kept, c, &u, ship, testing.as_ref(), rerun.as_ref())
            .map(Box::new)
            .map(InFlight::Item);
    }
    if let Some(b) = &c.runner.building {
        return building(kept, c, &u, b).map(Box::new).map(InFlight::Item);
    }
    Ok(match ship.filter(|s| s.release == StageState::Done) {
        Some(s) => InFlight::Released {
            version: s.version.clone(),
            at: released_at(c.with.log, &s.version, c.now),
        },
        None => InFlight::Nothing,
    })
}

/// When the release was cut, as the log said it; none when the log has no line for it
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

/// What the item's file says: its id, size, kind, the text of each part file (in the order its JSON lists them) and whether its
/// id is lifted by a VIP mark. All empty when the file is not found
#[derive(Default)]
pub(super) struct ItemFile {
    pub id: String,
    pub size: Option<Size>,
    pub kind: Option<Kind>,
    pub md: Vec<String>,
    pub vip: bool,
}

/// The item's file in its lane's queue folder, else its done folder
pub(super) fn item_file(kept: &mut Kept, c: &Ctx, title: &str) -> ItemFile {
    let queue = DevHome::of(c.with.tools).join("queue");
    for sub in [c.row.folder.to_string(), format!("done/{}", c.row.folder)] {
        let found = items::fields_in(kept, &queue, &sub)
            .rows
            .into_iter()
            .find(|(i, _, _)| items::same_title(&i.title, title));
        if let Some((i, _, _)) = found {
            let md = i
                .content
                .iter()
                .map(|p| kept.read(&queue.join(p)).unwrap_or_default())
                .collect();
            let vip = c.vip.contains(&i.id);
            return ItemFile {
                id: i.id,
                size: Some(i.size),
                kind: Some(i.kind),
                md,
                vip,
            };
        }
    }
    ItemFile::default()
}

/// What a build of this item cost on its own: its session's cost so far while it builds; once it answered READY, the build of
/// the lane whose result starts with its commit, else names its title; none when that is not known
pub(super) fn units(c: &Ctx, building: Option<&Building>, commit: &str, item: &str) -> Option<f64> {
    if let Some(b) = building {
        return match b.cost {
            Ok(Cost::Units(u)) => Some(u),
            _ => None,
        };
    }
    finished(c, commit, item).map(|b| b.units)
}

/// The build of the lane that finished this item: the one whose result starts with its commit, else names its title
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

/// The item being built, nothing in flight before it
fn building(kept: &mut Kept, c: &Ctx, u: &hang::Usual, b: &Building) -> Result<Flight, Error> {
    let item = dots_off(&b.item);
    let ItemFile {
        id,
        size,
        kind,
        md: parts,
        vip,
    } = item_file(kept, c, &item);
    let first = parts.first().map_or("", String::as_str);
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
    // the part began at the runner's last "start:" line: a session that falls over to another source, a review or a resume starts a new one
    let began = c
        .lines
        .iter()
        .rfind(|l| l.contains(" start: "))
        .and_then(|l| stamp_at(l))
        .unwrap_or_else(|| hang::since(c.now, b.seconds));
    let build = match b.stage {
        Session::Plan => stages::planning(b.minutes, &hm(began)),
        Session::Build => {
            let left = (expected - b.minutes as f64).max(0.0);
            stages::building(
                b.minutes,
                b.seconds,
                expected,
                &hm(c.now + SignedDuration::from_secs_f64(left * 60.0)),
            )
        }
    };
    let at = Where {
        repo: &c.with.tools.join(".."),
        plans: &DevHome::of(c.with.tools).join("state/plans"),
        lane: c.row.folder,
    };
    let row = if id.is_empty() {
        None
    } else {
        partsrow::read(kept, &at, &id, first, &item, c.lines, &hm(began), c.now)
    }; // no item file: no row
    let mut all = vec![build];
    all.extend(stages::to_come(u.push, u.release));
    c.mark(&mut all, c.stuck_build(expected));
    Ok(Flight {
        item: Fold {
            title: &item,
            parts: &parts,
        }
        .building(c.lines)
        .unwrap_or_else(|| parts::in_flight(&item, first, None)),
        commit: String::new(),
        pushed: None,
        size,
        kind: kind.clone(),
        units: units(c, Some(b), "", &item),
        usual: buildcosts::expected(c.with.built, sized.0, sized.1),
        stages: all,
        since: hm(began),
        by: None,
        release_eta: hm(c.now
            + SignedDuration::from_secs_f64(
                ((expected - b.minutes as f64).max(0.0) + u.push + u.release) * 60.0,
            )),
        vip,
        check_logs: vec![],
        parts: row,
        step: None,
    })
}
