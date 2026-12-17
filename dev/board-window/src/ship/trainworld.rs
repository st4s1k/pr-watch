use super::cargo::{Cargo, Checks, Run, CRATES};
use super::cicheck::{CiOutcome, CiWorld};
use super::ciworld::RealCi;
use super::clash::Clash;
use super::clock::Clock;
use super::flight::Flight;
use super::git::Git;
use super::held::Held;
use super::lane::Lane;
use super::process::Process;
use super::push::Push;
use super::release::ShipRelease;
use super::short;
use super::train::{StackedCar, TrainCar, TrainCheck, TrainLog, TrainResult, TrainWorld};
use super::world::{Real, CLEAN_IGNORED};
use super::MAIN;
use crate::buildsdisk::BuildsDisk;
use crate::cmds::devhome::DevHome;
use crate::cmds::files;
use crate::cmds::lanemark::LaneMark;
use crate::cmds::targetsweep::TargetSweep;
use crate::cmds::testsweep::TestSweep;
use crate::control::start::STOPPED;
use crate::control::stop::StopAll;
use crate::program::Program;
use crate::toolsland::checkparts::CheckParts;
use crate::toolsland::world::Real as ToolsReal;
use crate::toolsland::ToolsLand;
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;

const FIRST_RUN: [&str; 5] = ["tests", "types", "plugin", "readers", "strings"];
const TRAIN_LOCK: &str = ".train.lock";
const TRAIN_REPLAYS: u32 = 3;

#[derive(Serialize, Deserialize)]
struct SavedChecks {
    app: bool,
    guard: bool,
    devboard: bool,
    crates: Vec<String>,
}

impl SavedChecks {
    fn from_checks(checks: &Checks) -> Self {
        Self {
            app: checks.app,
            guard: checks.guard,
            devboard: checks.devboard,
            crates: checks.crates.iter().map(|c| (*c).to_string()).collect(),
        }
    }

    fn into_checks(self) -> Checks {
        let crates = CRATES
            .into_iter()
            .filter(|dir| self.crates.iter().any(|saved| saved == dir))
            .collect();
        Checks {
            app: self.app,
            guard: self.guard,
            devboard: self.devboard,
            crates,
            touched: Box::default(),
        }
    }
}

#[derive(Serialize, Deserialize)]
enum SavedResult {
    Shipped {
        sha: String,
    },
    Failed {
        sha: String,
        bad: Vec<String>,
        log: String,
        checks: SavedChecks,
    },
    Conflict {
        why: String,
        #[serde(default)]
        tip: Option<String>,
    },
    NoCi,
    Stopping,
}

impl SavedResult {
    fn from_result(result: &TrainResult) -> Self {
        match result {
            TrainResult::Shipped { sha } => Self::Shipped { sha: sha.clone() },
            TrainResult::Failed {
                sha,
                bad,
                log,
                checks,
            } => Self::Failed {
                sha: sha.clone(),
                bad: bad.clone(),
                log: log.clone(),
                checks: SavedChecks::from_checks(checks),
            },
            TrainResult::Conflict { why, tip } => Self::Conflict {
                why: why.clone(),
                tip: tip.clone(),
            },
            TrainResult::NoCi => Self::NoCi,
            TrainResult::Stopping => Self::Stopping,
        }
    }

    fn into_result(self) -> TrainResult {
        match self {
            Self::Shipped { sha } => TrainResult::Shipped { sha },
            Self::Failed {
                sha,
                bad,
                log,
                checks,
            } => TrainResult::Failed {
                sha,
                bad,
                log,
                checks: checks.into_checks(),
            },
            Self::Conflict { why, tip } => TrainResult::Conflict { why, tip },
            Self::NoCi => TrainResult::NoCi,
            Self::Stopping => TrainResult::Stopping,
        }
    }
}

pub struct TrainReal<'a> {
    real: &'a Real,
    seen_shas: RefCell<Vec<String>>,
}

impl<'a> TrainReal<'a> {
    pub fn of(real: &'a Real) -> Self {
        Self {
            real,
            seen_shas: RefCell::new(vec![]),
        }
    }

    fn record_seen(&self, sha: &str) {
        if sha.is_empty() {
            return;
        }
        let mut seen = self.seen_shas.borrow_mut();
        if !seen.iter().any(|s| s == sha) {
            seen.push(sha.to_string());
        }
    }

    fn car_commits(&self, car: &TrainCar) -> Vec<String> {
        let mut args = vec![
            "rev-list".to_string(),
            "--reverse".to_string(),
            car.sha.clone(),
            "--not".to_string(),
            MAIN.to_string(),
        ];
        if !car.base.is_empty() {
            args.push(car.base.clone());
        }
        let seen = self.seen_shas.borrow();
        for other in seen.iter() {
            if other != &car.sha && self.real.is_ancestor(other, &car.sha) {
                args.push(other.clone());
            }
        }
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        self.real
            .out(&refs)
            .lines()
            .filter(|l| !l.is_empty())
            .map(String::from)
            .collect()
    }

    fn update_lane_marks(&self, stacked: &[StackedCar], tip: &str) {
        for item in stacked {
            if item.car.lane == "tools" || Lane::hand_pid(&item.car.folder).is_some() {
                continue;
            }
            let marks = if item.car.marks.is_empty() {
                Lane::of(&item.car.lane, "", "", &item.car.folder).marks
            } else {
                item.car.marks.clone()
            };
            if let Err(why) = LaneMark::run(
                &self.real.q.tools,
                &[marks, "shipped".to_string(), tip.to_string()],
            ) {
                self.real
                    .say(&format!("  the last shipped sha was not kept: {why}"));
            }
        }
    }

    fn state(&self, rel: &str) -> PathBuf {
        DevHome::of(&self.real.q.tools).join("state").join(rel)
    }

    fn queue_dir(&self) -> PathBuf {
        self.state("train")
    }

    fn done_dir(&self) -> PathBuf {
        self.state("train-done")
    }

    fn train_tree(&self) -> PathBuf {
        self.real.work.join("train")
    }

    fn car_file_name(car: &TrainCar) -> String {
        format!(
            "{:020}-{}-{}-{}.json",
            car.queued_at.max(0),
            car.pid,
            short(&car.sha),
            Self::safe_id(&car.id)
        )
    }

    fn safe_id(id: &str) -> String {
        id.chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                    c
                } else {
                    '-'
                }
            })
            .collect()
    }

    fn atomic_write(path: &Path, text: &str) {
        let _ = path.parent().map(fs::create_dir_all);
        let tmp = PathBuf::from(format!("{}.tmp.{}", path.display(), std::process::id()));
        if fs::write(&tmp, text).is_ok() {
            let _ = fs::rename(&tmp, path);
        }
    }

    fn prepare_train_tree(&self, base: &str) -> bool {
        let dir = self.train_tree();
        if !dir.is_dir() {
            let _ = dir.parent().map(fs::create_dir_all);
            if !self
                .real
                .git(&[
                    "worktree",
                    "add",
                    "-q",
                    "--detach",
                    &dir.display().to_string(),
                    base,
                ])
                .ok()
            {
                return false;
            }
        }
        let branch = &self.real.q.branch;
        branch.run(&dir, &["cherry-pick", "--abort"], "");
        branch.run(&dir, &["rebase", "--abort"], "");
        branch
            .run(&dir, &["checkout", "-q", "-f", "--detach", base], "")
            .ok()
            && branch.run(&dir, &["reset", "-q", "--hard", base], "").ok()
            && branch.run(&dir, &CLEAN_IGNORED, "").ok()
    }

    fn run_local_cargo(&self, sha: &str, checks: &Checks) -> Option<(Vec<String>, String)> {
        let tree = self.train_tree();
        if !self.prepare_train_tree(sha) {
            return None;
        }
        let log = DevHome::of(&self.real.q.tools)
            .join("sessions")
            .join(format!("train-cargo-{}.log", short(sha)));
        let lock = Cargo::slots_in(&Cargo::home())[0].clone();
        let (sweeper, builds) = (Cargo::home(), BuildsDisk::here().mount().to_path_buf());
        let _ = TargetSweep::stamp(&sweeper, &builds, &self.real.q.tools, &tree);
        let build = short(sha);
        let mut around = |run: &mut Run| {
            self.real
                .say(&format!("  {build} waits for the cargo lock"));
            let what = format!("train cargo of {build}");
            let _slot = self
                .real
                .take_slot(&lock, &what, &format!("runs {what}"), Some(&log));
            self.real.say(&format!("  {build} runs cargo tests"));
            let bad = run();
            let _ = TestSweep::run(&self.real.q.tools, &[tree.display().to_string()]);
            bad
        };
        let (root, program) = (Cargo::rust_root(&tree), Program::cargo());
        let cargo = Cargo {
            root: &root,
            log: &log,
            program: &program,
        };
        let mut flakes: Vec<String> = vec![];
        let mut on_flakes = |tests: &[String]| flakes.extend_from_slice(tests);
        let bad = cargo.run(checks, &mut around, &mut on_flakes);
        let _ = TargetSweep::used(&self.real.q.tools, &sweeper, &builds, &tree);
        if bad
            .first()
            .is_some_and(|s| s == super::cargo::CARGO_MISSING)
        {
            return None;
        }
        Some((bad, log.display().to_string()))
    }

    fn run_tools_checks(&self, sha: &str) -> Result<(), (Vec<String>, String)> {
        let tree = self.train_tree();
        if !self.prepare_train_tree(sha) {
            return Err((vec!["train checkout".to_string()], String::new()));
        }
        let dev = tree.join("dev");
        let log = DevHome::of(&self.real.q.tools)
            .join("sessions")
            .join(format!("train-tools-{}.log", short(sha)));
        let mut run = |parts: &[String], to: &Path, append: bool| {
            let _ = to.parent().map(fs::create_dir_all);
            let out = if append {
                fs::OpenOptions::new().create(true).append(true).open(to)
            } else {
                fs::File::create(to)
            };
            let Ok((out, err)) = out.and_then(|out| Ok((out.try_clone()?, out))) else {
                return -1;
            };
            let mut cmd = Program::part(&self.real.q.tools);
            cmd.args(["check", "--no-update"])
                .args(parts)
                .current_dir(&dev)
                .stdin(Stdio::null())
                .stdout(out)
                .stderr(err);
            Process::own_env(&mut cmd);
            cmd.env("PR_WATCH_TOOLS", &dev);
            cmd.status().ok().and_then(|s| s.code()).unwrap_or(-1)
        };
        let mut flakes = vec![];
        let passed = CheckParts::run(&mut run, &FIRST_RUN, &log, false, &mut |parts| {
            flakes.extend_from_slice(parts);
        });
        if passed {
            Ok(())
        } else {
            let text = fs::read_to_string(&log).unwrap_or_default();
            let mut failed = CheckParts::failed(&text);
            if failed.is_empty() {
                failed.push("tools check".to_string());
            }
            Err((failed, log.display().to_string()))
        }
    }

    pub(super) fn led_by_other(real: &Real) -> bool {
        let lock = DevHome::of(&real.q.tools).join("state").join(TRAIN_LOCK);
        fs::read_to_string(lock.join("pid"))
            .is_ok_and(|pid| pid.trim() != std::process::id().to_string())
            && !Self::lock_dead(&lock)
    }

    fn record_checked(&self, sha: &str) {
        let ci = RealCi::from(self.real, sha);
        if let Some(tree) = ci.tree_of(sha) {
            ci.record_checked(sha, &tree);
        }
    }

    fn lock_dead(lock: &Path) -> bool {
        let Ok(pid) = fs::read_to_string(lock.join("pid")) else {
            return false;
        };
        pid.trim()
            .parse::<i32>()
            .is_ok_and(|p| p > 0 && !files::alive(p))
    }

    fn restack_all(&self, stacked: &[StackedCar]) -> Option<String> {
        let mut base = self.real.main_head();
        for item in stacked {
            base = self.stack_car(&base, &item.car)?;
        }
        Some(base)
    }

    fn check_moved(&self, old_tip: &str, new_tip: &str) -> bool {
        let delta = Checks::of(&self.real.changed_in(&format!("{old_tip}..{new_tip}")));
        let mut own = Checks::of(&self.real.changed_in(&format!("{MAIN}...{new_tip}")));
        if delta.is_empty() || (!delta.app && !own.devboard && own.crates.is_empty()) {
            return true;
        }
        if own.devboard
            && delta.crates.contains(&super::cargo::BOARD_CRATE)
            && !own.crates.contains(&super::cargo::BOARD_CRATE)
        {
            own.crates.push(super::cargo::BOARD_CRATE);
        }
        if !own.frees() {
            return true;
        }
        if !self.real.ship_at(new_tip) {
            return false;
        }
        Push::free_checked(self.real, self.real, new_tip, own).is_ok()
    }
}

impl TrainWorld for TrainReal<'_> {
    fn enqueue(&self, car: &TrainCar) {
        let dir = self.queue_dir();
        let _ = fs::create_dir_all(&dir);
        let path = dir.join(Self::car_file_name(car));
        if let Ok(json) = serde_json::to_string(car) {
            Self::atomic_write(&path, &format!("{json}\n"));
        }
    }

    fn dequeue_batch(&self, max: usize) -> Vec<TrainCar> {
        let dir = self.queue_dir();
        let mut names: Vec<PathBuf> = fs::read_dir(&dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.extension().is_some_and(|e| e == "json")
                    && !p
                        .file_name()
                        .and_then(|n| n.to_str())
                        .is_some_and(|n| n.contains(".tmp."))
            })
            .collect();
        names.sort();
        let mut batch = Vec::new();
        for path in names.into_iter().take(max) {
            let Ok(text) = fs::read_to_string(&path) else {
                continue;
            };
            let _ = fs::remove_file(&path);
            if let Ok(car) = serde_json::from_str::<TrainCar>(&text) {
                self.record_seen(&car.sha);
                batch.push(car);
            }
        }
        batch
    }

    fn try_lead(&self) -> bool {
        let lock = self.state(TRAIN_LOCK);
        let _ = lock.parent().map(fs::create_dir_all);
        for _ in 0..2 {
            match fs::create_dir(&lock) {
                Ok(()) => {
                    let _ = fs::write(lock.join("pid"), std::process::id().to_string());
                    return true;
                }
                Err(e)
                    if e.kind() == std::io::ErrorKind::AlreadyExists && Self::lock_dead(&lock) =>
                {
                    let _ = fs::remove_dir_all(&lock);
                }
                Err(_) => return false,
            }
        }
        false
    }

    fn release_lead(&self) {
        let lock = self.state(TRAIN_LOCK);
        if fs::read_to_string(lock.join("pid"))
            .is_ok_and(|pid| pid.trim() == std::process::id().to_string())
        {
            let _ = fs::remove_dir_all(&lock);
        }
    }

    fn write_result(&self, id: &str, result: &TrainResult) {
        let path = self.done_dir().join(format!("{}.json", Self::safe_id(id)));
        if let Ok(json) = serde_json::to_string(&SavedResult::from_result(result)) {
            Self::atomic_write(&path, &format!("{json}\n"));
        }
    }

    fn read_result(&self, id: &str) -> Option<TrainResult> {
        let path = self.done_dir().join(format!("{}.json", Self::safe_id(id)));
        let text = fs::read_to_string(&path).ok()?;
        let saved: SavedResult = serde_json::from_str(&text).ok()?;
        let _ = fs::remove_file(&path);
        Some(saved.into_result())
    }

    fn coalesce_secs(&self) -> u64 {
        std::env::var("PRW_TRAIN_COALESCE")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(super::train::COALESCE_SECS)
    }

    fn fetch_main(&self) -> String {
        self.real.fetch();
        self.real.main_head()
    }

    fn stack_car(&self, base: &str, car: &TrainCar) -> Option<String> {
        self.record_seen(&car.sha);
        let commits = self.car_commits(car);
        if commits.is_empty() {
            return self.prepare_train_tree(base).then(|| base.to_string());
        }
        if self.real.is_ancestor(base, &car.sha) {
            let between: Vec<String> = self
                .real
                .out(&["rev-list", "--reverse", &format!("{base}..{}", car.sha)])
                .lines()
                .filter(|l| !l.is_empty())
                .map(String::from)
                .collect();
            let expected = self.real.out(&["config", "user.email"]);
            let authors_ok = expected.is_empty()
                || self
                    .real
                    .out(&["log", "--format=%ae", &format!("{base}..{}", car.sha)])
                    .lines()
                    .filter(|l| !l.is_empty())
                    .all(|e| e.trim() == expected.trim());
            if between == commits && authors_ok {
                return self.prepare_train_tree(&car.sha).then(|| car.sha.clone());
            }
        }
        if !self.prepare_train_tree(base) {
            return None;
        }
        let dir = self.train_tree();
        let with = Clash::drivers(&self.real.q.tools);
        let branch = &self.real.q.branch;
        for commit in &commits {
            let mut args: Vec<&str> = with.iter().map(String::as_str).collect();
            args.extend(["cherry-pick", commit.as_str()]);
            if !branch.run(&dir, &args, "").ok()
                || !branch
                    .run(
                        &dir,
                        &[
                            "commit",
                            "--amend",
                            "--no-edit",
                            "--reset-author",
                            "--no-verify",
                        ],
                        "",
                    )
                    .ok()
            {
                branch.run(&dir, &["cherry-pick", "--abort"], "");
                branch.run(&dir, &["reset", "-q", "--hard", base], "");
                return None;
            }
        }
        let head = branch
            .run(&dir, &["rev-parse", "HEAD"], "")
            .stdout
            .trim()
            .to_string();
        (!head.is_empty()).then_some(head)
    }

    fn check_tip(&self, stacked: &[StackedCar]) -> TrainCheck {
        let Some(last) = stacked.last() else {
            return TrainCheck::Green;
        };
        if self.stopped() {
            return TrainCheck::Stopping;
        }
        let tip = &last.tip;
        let files = self.real.changed_in(&format!("{MAIN}..{tip}"));
        let checks = Checks::of(&files);
        let already_checked = self.real.cloud_checked(tip)
            || (stacked.len() == 1
                && tip != &last.car.sha
                && self.real.cloud_checked(&last.car.sha)
                && self.check_moved(&last.car.sha, tip));
        let mut ran_here = false;
        if !checks.is_empty() && !already_checked {
            let handled = if Cargo::cloud_covers(&checks) {
                match self.real.ci_check(tip) {
                    CiOutcome::Green { .. } => Ok(()),
                    CiOutcome::Red { bad, log } => Err((bad, log)),
                    CiOutcome::Unavailable(_) => return TrainCheck::NoCi,
                }
            } else {
                ran_here = true;
                match self.run_local_cargo(tip, &checks) {
                    Some((bad, _)) if bad.is_empty() => Ok(()),
                    Some((bad, log)) => Err((bad, log)),
                    None => return TrainCheck::Stopping,
                }
            };
            if let Err((bad, log)) = handled {
                return TrainCheck::Red { bad, log, checks };
            }
        }
        if stacked.iter().any(|s| s.car.lane == "tools") {
            if let Err((bad, log)) = self.run_tools_checks(tip) {
                return TrainCheck::Red { bad, log, checks };
            }
        }
        if ran_here {
            self.record_checked(tip);
        }
        TrainCheck::Green
    }

    fn push_tip(&self, stacked: &[StackedCar]) -> Option<String> {
        let last = stacked.last()?;
        let mut tip = last.tip.clone();
        let mut replays = 0;
        self.real.fetch();
        loop {
            if !self.real.is_ancestor(MAIN, &tip) {
                if replays == TRAIN_REPLAYS {
                    return None;
                }
                let moved = self.restack_all(stacked)?;
                if !self.check_moved(&tip, &moved) {
                    return None;
                }
                tip = moved;
                replays += 1;
            }
            let held = Held::take(
                self.real,
                &format!("train push of {}", short(&tip)),
                "pushes the merge train",
            );
            self.real.fetch();
            if !self.real.is_ancestor(MAIN, &tip) {
                drop(held);
                continue;
            }
            if !self.real.push(&tip) {
                return None;
            }
            self.real.say(&format!("  pushed {} to main", short(&tip)));
            for item in stacked {
                if item.car.lane != "tools" {
                    Flight::note_pushed_for(
                        self.real,
                        self.real,
                        &item.car.folder,
                        &item.car.sha,
                        &tip,
                    );
                }
            }
            let mut kind = self.real.kind_left();
            for item in stacked {
                if Push::bumps(&item.car.lane) {
                    let bump = Push::bump_of(
                        self.real,
                        self.real,
                        self.real,
                        &item.car.lane,
                        Some(&item.car.folder),
                        &item.car.sha,
                    );
                    kind = Push::bigger(&kind, bump);
                }
            }
            self.real.keep_kind(&kind);
            self.update_lane_marks(stacked, &tip);
            return Some(tip);
        }
    }

    fn mark_shipped(&self, stacked: &[StackedCar], sha: &str) {
        let mut tools_land = ToolsReal::at(&self.real.q.tools);
        tools_land.train = false;
        let land = ToolsLand::new(
            &tools_land,
            &tools_land,
            &tools_land,
            &tools_land,
            &tools_land,
        );
        for item in stacked {
            if item.car.lane == "tools" {
                land.queue_after(&item.car.title, &short(sha));
            } else {
                Flight::note_pushed_for(self.real, self.real, &item.car.folder, &item.car.sha, sha);
                Flight::mark_shipped(
                    self.real,
                    self.real,
                    self.real,
                    &item.car.folder,
                    &item.car.titles,
                    sha,
                );
            }
        }
    }

    fn sleep(&self, seconds: u64) {
        self.real.sleep(seconds);
    }

    fn now(&self) -> i64 {
        self.real.seconds()
    }

    fn stopped(&self) -> bool {
        StopAll::stops_now(&fs::read_to_string(self.state(STOPPED)).unwrap_or_default())
    }
}

impl TrainLog for TrainReal<'_> {
    fn say(&self, line: &str) {
        self.real.say(line);
    }
}
