// A runner lane's In flight (the read in Rust, part 7): the item furthest along as four stages, Build, Check, Push and Release,
// each waiting, running, done, failed or held, with its number, its words and its weight on the journey bar; else the item being
// built; else the last release, or nothing. For the Features, Bugs, Tests and Refactor lanes (the Tools lane's is tools.rs). A stage
// that is stuck says so (hang.rs). A state the window has no word for, or a git call that fails, is that lane's error, shown red
// and counted in the header: never a guess. Rust only.
use crate::control::builder::{self, kept};
use crate::Error;
use super::building::{Building, Session};
use super::buildcosts::{self, Built};
use super::fold;
use super::hang::{self, Note};
use super::holds::Holds;
use super::items::{self, dots_off, Kind, Size};
use super::lanes::stamp_at;
use super::laststep::LastStep;
use super::parts;
use super::partsrow::{self, PartsRow, Where};
use super::procs::Proc;
use super::runner::{self, Runner};
use super::sessions::{Cost, Sessions};
use super::shipped::{own_suites, shipped};
use super::shipping::StageState;
use super::stages::{self, Stage};
use super::stuckstage::{mark, stuck_build};
use super::vipneeds;
use super::{when, Kept};
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};
use serde::{Deserialize, Serialize};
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
    let steps = [("scripts", "syntax"), ("docs", "docs"), ("cargo tests", "cargo"), ("changed files' tests", "tests")];
    steps.iter().filter(|_| !commit.is_empty()).map(|(step, file)| (step.to_string(), format!("sessions/{file}-{commit}.log"))).collect()
}

/// What a lane has in flight: an item, the last release (nothing else is on its way), or nothing
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub enum InFlight {
    Item(Flight),
    Released { version: String, at: Option<String> },
    Nothing,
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
    Row { key: "queue", folder: "app", how: "runner", dog: "the runner", own: "" },
    Row { key: "bugs", folder: "bugs", how: "bugs", dog: "the bug runner", own: "bugs" },
    Row { key: "testfix", folder: "tests", how: "testfix", dog: "the tests runner", own: "testfix" },
    Row { key: "refactor", folder: "refactor", how: "refactor", dog: "the Refactor runner", own: "refactor" },
];

/// The four, then one row for each runner key that is a builder 2 or more: its lane's folder and how, its own key
fn rows(runners: &[(&'static str, Result<Runner, Error>)]) -> Vec<Row> {
    let mut all: Vec<Row> = ROWS.into();
    for (key, _) in runners {
        let Some((lane, n)) = builder::of_key(key) else { continue };
        let Some(base) = ROWS.iter().find(|r| r.key == lane.1) else { continue };
        all.push(Row { key, folder: base.folder, how: base.how, dog: kept(builder::name(base.dog, n)), own: key });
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
    /// The other runner holds the ship lock
    pub(super) theirs: bool,
    /// The other runner holds the cargo tests lock
    pub(super) cargo: bool,
    pub(super) asleep: Vec<Note>,
    /// The ids the VIP marks lift (vipneeds.rs)
    pub(super) vip: &'a [String],
}

/// "HH:MM" of a moment, this Mac's time
pub(super) fn hm(at: Timestamp) -> String {
    at.to_zoned(TimeZone::system()).strftime("%H:%M").to_string()
}

/// The In flight of the Features, Bugs, Tests and Refactor lanes, keyed as the read keys its lanes; a lane whose runner could not be
/// read has none (its card says why)
pub fn read(kept: &mut Kept, with: &Inputs, now: Timestamp) -> Vec<(&'static str, Result<InFlight, Error>)> {
    let keys: Vec<&str> = with.runners.iter().map(|(k, _)| *k).collect();
    let trees = runner::trees(with.table, with.panes, &keys);
    let lock = kept.read(&with.tools.join("state/.ship.lock/pid")).unwrap_or_default().trim().to_string();
    let cargo_lock = std::env::var_os("HOME").map(|h| std::path::Path::new(&h).join(".cargo/prw-test.lock/pid"));
    let cargo_lock = cargo_lock.and_then(|p| kept.read(&p)).unwrap_or_default().trim().to_string();
    let vip = vipneeds::lifted(kept, with.tools);
    let asleep = hang::notes(&kept.read(&with.tools.join("state/.mac-sleep")).unwrap_or_default());
    let mut out = vec![];
    for row in &rows(with.runners) {
        let Some(runner) = with.runners.iter().find(|(k, _)| *k == row.key).and_then(|(_, r)| r.as_ref().ok()) else { continue };
        let lines = with.apart.iter().find(|(k, _)| *k == row.key).map_or(&[][..], |(_, l)| l.as_slice());
        let held = with.held.pause.is_some() || with.held.lanes.contains_key(builder::of_key(row.key).map_or(row.key, |(lane, _)| lane.1));
        let others = |pid: &str| keys.iter().enumerate().any(|(i, k)| *k != row.key && *k != "tools" && trees[i].contains(pid)); // not its own, nor the tools runner's
        let theirs = !lock.is_empty() && others(&lock);
        let cargo = !cargo_lock.is_empty() && others(&cargo_lock);
        let c = Ctx { row, with, runner, lines, now, held, theirs, cargo, asleep: asleep.clone(), vip: &vip };
        out.push((row.key, lane(kept, &c)));
    }
    out
}

/// The lines for the header's "N not read": each lane's In flight that could not be made, with its reason
pub fn unread(flights: &[(&'static str, Result<InFlight, Error>)]) -> Vec<String> {
    flights.iter().filter_map(|(key, f)| Some(format!("In flight: {}: {}", super::done::name(key), f.as_ref().err()?))).collect()
}

fn lane(kept: &mut Kept, c: &Ctx) -> Result<InFlight, Error> {
    let u = hang::usuals(c.lines, c.with.log);
    let ship = c.runner.ship.as_ref();
    let (testing, rerun) = if c.row.key == "queue" { own_suites(c)? } else { (None, None) };
    // A pushed item that only waits for its release is a line, not the flight, once the lane builds a newer one
    let waits_only = |s: &super::shipping::Ship| s.push == StageState::Done && s.secs.is_none() && s.cut.is_none();
    let finishing = ship.is_some_and(|s| !s.parked && (s.shipping() || s.nothing) && !(c.runner.building.is_some() && waits_only(s)));
    if testing.is_some() || (ship.is_some() && (rerun.is_some() || finishing)) {
        return shipped(kept, c, &u, ship, testing.as_ref(), rerun.as_ref()).map(InFlight::Item);
    }
    if let Some(b) = &c.runner.building {
        return building(kept, c, &u, b).map(InFlight::Item);
    }
    Ok(match ship.filter(|s| s.release == StageState::Done) {
        Some(s) => InFlight::Released { version: s.version.clone(), at: released_at(c.with.log, &s.version, c.now) },
        None => InFlight::Nothing,
    })
}

/// When the release was cut, as the log said it; none when the log has no line for it
fn released_at(log: &[String], version: &str, now: Timestamp) -> Option<String> {
    let line = log.iter().rev().find(|l| l.split("  released ").nth(1).and_then(|r| r.split_whitespace().next()) == Some(version))?;
    Some(when::said(stamp_at(line)?, &now.to_zoned(TimeZone::system())))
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
    let queue = c.with.tools.join("queue");
    for sub in [c.row.folder.to_string(), format!("done/{}", c.row.folder)] {
        let found = items::fields_in(kept, &queue, &sub).rows.into_iter().find(|(i, _, _)| items::same_title(&i.title, title));
        if let Some((i, _, _)) = found {
            let md = i.content.iter().map(|p| kept.read(&queue.join(p)).unwrap_or_default()).collect();
            let vip = c.vip.contains(&i.id);
            return ItemFile { id: i.id, size: Some(i.size), kind: Some(i.kind), md, vip };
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
    let mine = c.with.built.iter().rev().filter(|b| b.lane == c.row.how);
    let titled = |b: &Built| b.ready.split_once(' ').is_some_and(|(_, t)| items::same_title(t, item));
    let found = mine.clone().find(|b| !commit.is_empty() && b.ready.starts_with(commit)).or_else(|| mine.clone().find(|b| titled(b)));
    found.map(|b| b.units)
}

/// The item being built, nothing in flight before it
fn building(kept: &mut Kept, c: &Ctx, u: &hang::Usual, b: &Building) -> Result<Flight, Error> {
    let item = dots_off(&b.item);
    let ItemFile { id, size, kind, md: parts, vip } = item_file(kept, c, &item);
    let first = parts.first().map_or("", String::as_str);
    let sized = (size.map_or("", Size::word), kind.as_ref().map_or("", Kind::word));
    let usual_build = c.with.usual.iter().find(|(k, _)| *k == c.row.key).and_then(|(_, m)| *m);
    let expected = buildcosts::minutes_of(c.with.built, sized.0, sized.1).or(usual_build).filter(|m| *m != 0.0).unwrap_or(30.0);
    let began = hang::since(c.now, b.seconds);
    let build = match b.stage {
        Session::Plan => stages::planning(b.minutes, &hm(began)),
        Session::Build => {
            let left = (expected - b.minutes as f64).max(0.0);
            stages::building(b.minutes, b.seconds, expected, &hm(c.now + SignedDuration::from_secs_f64(left * 60.0)))
        }
    };
    let at = Where { repo: &c.with.tools.join(".."), plans: &c.with.tools.join("state/plans"), lane: c.row.folder };
    let row = if id.is_empty() { None } else { partsrow::read(kept, &at, &id, first, &item, c.lines, &hm(began), c.now) }; // no item file: no row
    let mut all = vec![build];
    all.extend(stages::to_come(u.push, u.release));
    mark(c, &mut all, stuck_build(c, expected));
    Ok(Flight {
        item: fold::building(&item, &parts, c.lines).unwrap_or_else(|| parts::in_flight(&item, first, None)),
        commit: String::new(),
        pushed: None,
        size,
        kind: kind.clone(),
        units: units(c, Some(b), "", &item),
        usual: buildcosts::expected(c.with.built, sized.0, sized.1),
        stages: all,
        since: hm(began),
        by: None,
        release_eta: hm(c.now + SignedDuration::from_secs_f64(((expected - b.minutes as f64).max(0.0) + u.push + u.release) * 60.0)),
        vip,
        check_logs: vec![],
        parts: row,
        step: None,
    })
}
