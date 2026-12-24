use super::cargo::{Cargo, CargoEnd, Checks, Run, SlotWait};
use super::cicheck::CiCheck;
use super::ciworld::RealCi;
use super::clash::Clash;
use super::clock::Clock;
use super::cloudcheck::CloudCheck;
use super::devchecks::{DevChecks, DevEnd, DevParts};
use super::flight::Flight;
use super::freeze::Freeze;
use super::git::{CloudChecks, CutEnd, DraftRelease, Git, HandRefusal, ReleaseState};
use super::held::{CutLock, LandingTurn, RunsSince};
use super::hold::{LockWorld, OnStop, Slot, Step};
use super::lane::Lane;
use super::leftovers::Leftovers;
use super::macwait::MacWait;
use super::parsed::{Parsed, PARSE_SECONDS};
use super::process::Process;
use super::prw::Prw;
use super::queue::{ParkOutcome, ShipQueue};
use super::queueby::QueueBy;
use super::rebase::{Rebase, RebaseWorld as _};
use super::release::{ReleaseCut, ScanStop, ShipRelease, SymbolsKeep};
use super::sessionend::SessionEnd;
use super::shipenv::ShipEnv;
use super::steps::Steps;
use super::suite::Suite;
use super::symbols::{self, Symbols};
use super::trylock::TryLock;
use super::underway::{CiStart, NotStarted};
use super::undoes::UndoesMain;
use super::{short, Commit, ItemText, Replayed, ShipJoins, ShipWorld, MAIN};
use crate::actionsapi::{ActionsApi, HOST};
use crate::cmds::devhome::DevHome;
use crate::cmds::githubrelease::{GithubRelease, Repo};
use crate::cmds::lanemark::LaneMark;
use crate::cmds::releasebuild;
use crate::cmds::targetsweep::TargetSweep;
use crate::cmds::testsweep::TestSweep;
use crate::cmds::{files, queuedir};
use crate::control::holds::{Holds, ALL};
use crate::control::id_of;
use crate::control::start::STOPPED;
use crate::control::stop::StopAll;
use crate::github::Github;
use crate::githubrun::COPY;
use crate::loops::gate::GateAsk;
use crate::program::Program;
use crate::progress::lines::Lines;
use crate::queue::joined::Joined;
use crate::queue::pairs::Pairs;
use crate::queue::partfiles::PartFiles;
use crate::queue::priority::Priorities;
use crate::queue::ran::Ran;
use crate::queue::text::{slug_of, text_of};
use crate::queue::{Queue, BRANCH};
use crate::reader::itemcosts;
use crate::reader::items::{self, same_title, Priority};
use crate::reader::order::Order;
use crate::reader::parts::{self, Parts};
use crate::reader::queue::{known, text_in, At};
use crate::reader::releases::newest_release;
use crate::reader::Kept;
use crate::session::cmd::SessionCmd;
use crate::session::flags::Flags;
use crate::session::world::Real as SessionWorld;
use crate::session::{End, Opts, Texts};
use crate::testsjob;
use crate::testsjob::bugs::{Failed, Found};
use crate::testsjob::bugworld::Bugs;
use crate::watchdog::pressure;
use crate::Error;
use jiff::{Timestamp, Zoned};
use serde_json::Value;
use std::cell::RefCell;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

pub const LOCK: &str = ".ship.lock";
pub const LANDING: &str = ".landing.lock";
pub const KIND: &str = ".release-kind";
const CUT: &str = ".release.lock";
const SCAN_STOPPED_EXIT: i32 = 3;
const ASK_LIMIT: Duration = Duration::from_secs(10);
const LOOK: Duration = Duration::from_secs(30);
const ROOM_LOOK: u64 = 60;

pub const CLEAN_IGNORED: [&str; 8] = [
    "clean",
    "-fdxq",
    "-e",
    "target",
    "-e",
    "**/target",
    "-e",
    "target.gone",
];

pub struct Real {
    pub q: Queue,
    pub lane: Lane,
    pub work: PathBuf,
    pub home: PathBuf,
    pub cargo: PathBuf,
    pub coalesce: Option<u64>,
    pub draw: fn(&Real, &str, &str) -> bool,
    pub release_on_github: fn(&Real) -> bool,
    pub loud: bool,
    pub said: RefCell<Vec<String>>,
    pub answer: String,
    locked: RefCell<Option<(String, String)>>,
    landing: RefCell<Option<(String, String)>>,
}

pub(crate) struct RefusedPart<'a> {
    pub folder: &'a str,
    pub name: &'a str,
    pub title: &'a str,
    pub file: &'a Path,
    pub n: u32,
    pub why: &'a str,
    pub sha: &'a str,
}

impl Real {
    pub fn on(q: Queue, lane: Lane) -> Real {
        Real::on_with(q, lane, &ShipEnv::from_process())
    }

    pub fn on_with(q: Queue, lane: Lane, env: &ShipEnv) -> Real {
        let work = env.work.clone().unwrap_or_else(|| {
            q.branch
                .repo
                .parent()
                .unwrap_or(&q.branch.repo)
                .join("pr-watch-work")
        });
        let work = fs::canonicalize(&work).unwrap_or(work);
        Real {
            q,
            lane,
            work,
            home: env.home.clone(),
            cargo: Cargo::home(),
            coalesce: env.coalesce,
            draw: Real::draw_again,
            release_on_github: Real::github_builds_release,
            loud: true,
            said: RefCell::new(vec![]),
            answer: String::new(),
            locked: RefCell::new(None),
            landing: RefCell::new(None),
        }
    }

    fn shell(&self) -> Real {
        Real {
            q: self.q.clone(),
            lane: self.lane.clone(),
            work: self.work.clone(),
            home: self.home.clone(),
            cargo: self.cargo.clone(),
            coalesce: self.coalesce,
            draw: self.draw,
            release_on_github: self.release_on_github,
            loud: self.loud,
            said: RefCell::new(vec![]),
            answer: self.answer.clone(),
            locked: RefCell::new(None),
            landing: RefCell::new(None),
        }
    }

    pub fn mockup_part(&self, id: &str, brief: &str) -> Command {
        let end =
            crate::queue::pictures::Waits::end_file(&DevHome::of(&self.q.tools).join("state"), id);
        let repo = self.q.branch.repo.display().to_string();
        let end_path = end.display().to_string();
        let mut cmd = self.own_part(&["session", "mockup", &repo, &end_path, brief]);
        cmd.env_remove(crate::standing::ENV_FILE);
        cmd
    }

    pub fn draw_again(&self, id: &str, brief: &str) -> bool {
        let _ = fs::remove_file(crate::queue::pictures::Waits::end_file(
            &DevHome::of(&self.q.tools).join("state"),
            id,
        ));
        let mut part = self.mockup_part(id, brief);
        part.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .is_ok()
    }

    pub fn at(tools: &Path, folder: &str) -> Real {
        Real::at_with(tools, folder, &ShipEnv::from_process())
    }

    pub fn at_with(tools: &Path, folder: &str, env: &ShipEnv) -> Real {
        Real::on_with(
            Queue::at_with(tools, env),
            Lane::of(&env.lane, &env.worker, &env.who, folder),
            env,
        )
    }

    pub(crate) fn say_seeds(&self) {
        let (tools, tag, loud) = (self.q.tools.clone(), self.lane.tag.clone(), self.loud);
        crate::warmseed::WarmSeed::say_through(move |line| {
            Self::line_out(&tools, &tag, line, loud);
        });
    }

    pub fn filled(&self, text: &str) -> String {
        Texts::fill(
            text,
            &self.q.tools,
            &SessionWorld::app_state_dir(&self.home),
            &self.work,
            &self.q.branch.repo,
        )
    }

    pub(crate) fn state(&self, name: &str) -> PathBuf {
        DevHome::of(&self.q.tools).join("state").join(name)
    }

    pub(crate) fn git(&self, args: &[&str]) -> Ran {
        self.q.branch.run(&self.q.branch.repo, args, "")
    }

    pub(super) fn out(&self, args: &[&str]) -> String {
        self.git(args).stdout.trim().to_string()
    }

    pub(super) fn quiet(&self, args: &[&str]) -> bool {
        self.q.branch.quiet(&self.q.branch.repo, args, self.loud)
    }

    fn lock_kind(lock: &Path) -> &'static str {
        match lock.file_name().and_then(|n| n.to_str()) {
            Some(LOCK) => "ship-lock",
            Some(LANDING) => "landing-lock",
            Some(".tools-land.lock") => "tools-land-lock",
            _ => "lock",
        }
    }

    pub fn take_lock(&self, lock: &Path, what: &str, next: &str, log: Option<&Path>) {
        self.take_any(
            &[lock.to_path_buf()],
            Self::lock_kind(lock),
            what,
            next,
            log,
            OnStop::EndWait,
        );
    }

    pub fn take_slot(&self, first: &Path, what: &str, next: &str, log: Option<&Path>) -> Slot {
        self.wait_for_processes(what);
        Slot(self.take_any(
            &Cargo::slots_beside(first),
            "cargo-lock",
            what,
            next,
            log,
            OnStop::EndWait,
        ))
    }

    pub fn try_take_slot(&self, first: &Path, what: &str, next: &str) -> Option<Slot> {
        let state = DevHome::of(&self.q.tools).join("state");
        if pressure::held_in(&state) {
            return None;
        }
        let locks = Cargo::slots_beside(first);
        let _ = locks[0].parent().map(fs::create_dir_all);
        let stopped = self.state(crate::control::start::STOPPED);
        let pid = std::process::id().to_string();
        let w = LockWorld {
            stopped: &|| fs::read_to_string(&stopped).unwrap_or_default(),
            alive: &|pid| pid.parse::<i32>().is_ok_and(|p| p > 0 && files::alive(p)),
            sleep: &|_| {},
            say: &|_| {},
            ahead: false,
        };
        w.try_hold_any(
            &locks,
            &pid,
            &Step {
                who: &self.lane.who,
                what,
                next,
            },
        )
        .map(Slot)
    }

    fn run_cargo(
        &self,
        sha: &str,
        log: &str,
        checks: &Checks,
        steps: Steps,
        wait: SlotWait,
    ) -> CargoEnd {
        let (fix, tools, build) = (self.fix(), self.q.tools.clone(), short(sha));
        let lock = Cargo::slots_in(&self.cargo)[0].clone();
        let sweeper = self.cargo.clone();
        if let Err(why) = TargetSweep::stamp(&sweeper, &tools, &fix) {
            self.say(&format!("  target-sweep: {why}"));
        }
        let mut flakes: Vec<String> = vec![];
        let mut around = |run: &mut Run| {
            let what = format!("cargo of {build}");
            let _slot = match wait {
                SlotWait::Block => {
                    self.say(&format!("  {build} waits for the cargo lock"));
                    self.take_slot(&lock, &what, &format!("runs {what}"), Some(Path::new(log)))
                }
                SlotWait::SkipIfBusy => {
                    let Some(slot) = self.try_take_slot(&lock, &what, &format!("runs {what}"))
                    else {
                        self.say(&format!(
                            "  {build} skips quick checks (cargo slots busy, cloud check runs)"
                        ));
                        return None;
                    };
                    slot
                }
            };
            self.say(&format!("  {build} runs {}", steps.name()));
            let bad = run();
            let ended = Leftovers::end(&fix, "cargo check", &tools);
            if !ended.is_empty() {
                self.say(&ended);
            }
            let _ = TestSweep::run(&tools, &[fix.display().to_string()]);
            Some(bad)
        };
        let (root, program) = (Cargo::rust_root(&fix), Program::cargo());
        let cargo = Cargo {
            root: &root,
            log: Path::new(log),
            program: &program,
        };
        let mut on_flakes = |tests: &[String]| flakes.extend_from_slice(tests);
        let end = cargo.run_or_skip(steps, checks, &mut around, &mut on_flakes);
        if !flakes.is_empty() {
            self.flaky(sha, &flakes);
        }
        if let Err(why) = TargetSweep::used(&tools, &sweeper, &fix) {
            self.say(&format!("  target-sweep: {why}"));
        }
        end
    }

    fn wait_for_processes(&self, what: &str) {
        let state = DevHome::of(&self.q.tools).join("state");
        let stopped = self.state(crate::control::start::STOPPED);
        pressure::wait_for_room(
            &|| pressure::held_in(&state),
            &|| stopped.is_file(),
            &|line| {
                let line = format!("  {what} waits: {line}");
                Self::line_out(&self.q.tools, &self.lane.tag, &line, self.loud);
            },
            &|seconds| std::thread::sleep(Duration::from_secs(seconds)),
        );
    }

    fn take_any(
        &self,
        locks: &[PathBuf],
        kind: &str,
        what: &str,
        next: &str,
        log: Option<&Path>,
        on_stop: OnStop,
    ) -> PathBuf {
        let _wait = tracing::info_span!("wait", "for" = kind, what).entered();
        let _ = locks[0].parent().map(fs::create_dir_all);
        let stopped = self.state(crate::control::start::STOPPED);
        let (tools, tag, loud) = (&self.q.tools, &self.lane.tag, self.loud);
        let pid = std::process::id().to_string();
        let holds = |name: &str| {
            fs::read_to_string(self.state(name).join("pid")).is_ok_and(|on| on.trim() == pid)
        };
        let w = LockWorld {
            stopped: &|| match on_stop {
                OnStop::EndWait => fs::read_to_string(&stopped).unwrap_or_default(),
                OnStop::KeepWaiting => String::new(),
            },
            alive: &|pid| pid.parse::<i32>().is_ok_and(|p| p > 0 && files::alive(p)),
            sleep: &|seconds| std::thread::sleep(Duration::from_secs(seconds)),
            say: &|line| {
                Self::line_out(tools, tag, line, loud);
                let file = log.and_then(|log| {
                    fs::OpenOptions::new()
                        .create(true)
                        .append(true)
                        .open(log)
                        .ok()
                });
                let _ = file.map(|mut file| writeln!(file, "{}", line.trim()));
            },
            ahead: on_stop == OnStop::EndWait && (holds(LOCK) || holds(LANDING)),
        };
        w.hold_any(
            locks,
            &pid,
            &Step {
                who: &self.lane.who,
                what,
                next,
            },
        )
    }

    pub(crate) fn words(&self, folder: &str, name: &str) -> Option<String> {
        let item = self
            .q
            .pairs
            .read(&Pairs::rel_of("queued", folder, name))
            .ok()?;
        Some(text_of(&item, &self.q.pairs.md(&item)))
    }

    pub fn own_part(&self, words: &[&str]) -> Command {
        let mut part = Program::part(&self.q.tools);
        part.args(words);
        if QueueBy::runner_named() {
            part.env_remove("QUEUE_BY");
        }
        part
    }

    fn release_log(&self, version: &str) -> PathBuf {
        DevHome::of(&self.q.tools)
            .join("sessions")
            .join(format!("release-{version}.log"))
    }

    fn freeze_file(&self, folder: &str) -> PathBuf {
        let state = DevHome::of(&self.q.tools).join("state");
        state.join(LaneMark::file_name(folder))
    }

    fn flight_file(&self, folder: &str) -> PathBuf {
        self.state(&format!("shipping-{folder}.json"))
    }

    pub(crate) fn add_detached_tree(&self, dir: &Path, rev: &str) -> bool {
        let folder = dir.display().to_string();
        self.git(&["worktree", "unlock", &folder]);
        self.git(&["worktree", "prune"]);
        self.git(&["worktree", "add", "-q", "--detach", &folder, rev])
            .ok()
    }

    fn prepare_tree(&self, dir: PathBuf) -> PathBuf {
        if !dir.is_dir() {
            self.add_detached_tree(&dir, MAIN);
        }
        self.q.branch.run(&dir, &["rebase", "--abort"], "");
        self.q.branch.run(&dir, &["reset", "-q", "--hard"], "");
        dir
    }

    fn ship_tree(&self) -> PathBuf {
        self.prepare_tree(self.work.join("ship"))
    }

    fn replay_tree(&self) -> PathBuf {
        if self.locked.borrow().is_some() {
            self.ship_tree()
        } else {
            self.prepare_tree(self.fix())
        }
    }

    pub fn replay_with(
        &mut self,
        dir: &Path,
        sha: &str,
        onto: &str,
        from: &str,
        session: &mut dyn FnMut(&str, &str) -> End,
    ) -> String {
        Rebase::replay(&mut Clash { w: self, session }, dir, sha, onto, from)
    }

    pub fn clash_flags(&self, held: bool) -> Flags {
        Flags {
            held: held.then(|| self.state(LOCK).display().to_string()),
            ..Flags::default()
        }
    }

    pub fn clash_opts(folder: &str, held: bool) -> Opts<'static> {
        Opts {
            ends: if held {
                String::new()
            } else {
                folder.to_string()
            },
            ..Opts::default()
        }
    }

    pub fn replay_or_wait(
        &mut self,
        dir: &Path,
        sha: &str,
        onto: &str,
        from: &str,
        session: &mut dyn FnMut(&str, &str) -> End,
    ) -> Replayed {
        let mut waits = false;
        let mut run = |task: &str, label: &str| {
            let end = session(task, label);
            waits |= end.cannot_start();
            end
        };
        match self.replay_with(dir, sha, onto, from, &mut run) {
            _ if waits => Replayed::WaitsForSource,
            moved if moved.is_empty() => Replayed::Failed,
            moved => Replayed::On(moved),
        }
    }

    fn replay_by_hand(&mut self, dir: &Path, sha: &str, onto: &str, from: &str) -> Replayed {
        let session = &mut |_: &str, _: &str| End::default();
        let mut clash = Clash { w: self, session };
        if clash.rebase(dir, sha, onto, from) {
            return Replayed::On(clash.head(dir));
        }
        let files = clash.conflicts(dir).join(" ");
        clash.abort(dir);
        if files.is_empty() {
            return Replayed::Failed;
        }
        self.say(&format!("  {} clashes with main in {files}", short(sha)));
        Replayed::Clashes
    }

    pub(crate) fn replay_in(
        &mut self,
        dir: &Path,
        sha: &str,
        onto: &str,
        from: &str,
        held: bool,
    ) -> Replayed {
        if self.lane.is_hand() {
            return self.replay_by_hand(dir, sha, onto, from);
        }
        let (tools, repo, flags) = (
            self.q.tools.clone(),
            self.q.branch.repo.clone(),
            self.clash_flags(held),
        );
        let folder = self.lane.folder.clone();
        let title = Flight::record_of(self, self, &folder, sha)
            .and_then(|record| record.titles.into_iter().next())
            .unwrap_or_default();
        self.replay_or_wait(dir, sha, onto, from, &mut |task: &str, label: &str| {
            let end = QueueBy::as_no_runner(|| {
                SessionCmd::start_as(
                    &tools,
                    &repo,
                    task,
                    label,
                    Self::clash_opts(&folder, held),
                    flags.clone(),
                )
            });
            if !title.is_empty() {
                itemcosts::rebased_now(&tools, &folder, &title, &end.answer);
            }
            end
        })
    }

    pub(crate) fn line_out(tools: &Path, tag: &str, line: &str, loud: bool) {
        files::say(tools, &format!("{tag}{line}"));
        if loud {
            println!("{} {tag}{line}", Queue::now());
        }
    }

    fn queuedir(&self, words: &[&str]) -> Result<String, Error> {
        queuedir::run_on(
            &self.q,
            &words
                .iter()
                .map(std::string::ToString::to_string)
                .collect::<Vec<_>>(),
        )
    }

    pub(super) fn fix(&self) -> PathBuf {
        self.work.join(&self.lane.fix)
    }

    fn tree_at(&self, dir: &Path, sha: &str) -> bool {
        if dir.is_dir() {
            return self
                .q
                .branch
                .run(dir, &["checkout", "-q", "-f", "--detach", sha], "")
                .ok()
                && self
                    .q
                    .branch
                    .run(dir, &["reset", "-q", "--hard", sha], "")
                    .ok();
        }
        self.add_detached_tree(dir, sha)
    }

    fn flaky(&self, sha: &str, tests: &[String]) {
        Failed::queue_flakes(&mut Bugs(self), sha, tests);
    }

    pub fn words_changed_at(&self, title: &str) -> Option<u64> {
        let name = self.q.exact(&self.lane.folder, title).into_iter().next()?;
        let item = self
            .q
            .pairs
            .read(&Pairs::rel_of("queued", &self.lane.folder, &name))
            .ok()?;
        let at = fs::metadata(self.q.pairs.root.join(item.text_path()))
            .ok()?
            .modified()
            .ok()?;
        Some(at.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs())
    }

    pub fn parked_build(&self, title: &str) -> Option<String> {
        let slug = slug_of(title);
        let ran = self.git(&[
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("refs/parked/{slug}^{{commit}}"),
        ]);
        let sha = ran.stdout.trim().to_string();
        if !ran.ok() || sha.is_empty() {
            return None;
        }
        let built: u64 = self
            .out(&["log", "-1", "--format=%ct", &sha])
            .parse()
            .ok()?;
        self.words_changed_at(title)
            .is_none_or(|changed| changed <= built)
            .then_some(sha)
    }

    pub fn keep_parked_ref(&self, title: &str, rev: &str) {
        let slug = slug_of(title);
        self.git(&["update-ref", &format!("refs/parked/{slug}"), rev]);
    }

    pub fn drop_parked_ref(&self, title: &str) {
        let parked = format!("refs/parked/{}", slug_of(title));
        let kept = self.out(&["rev-parse", "--verify", "--quiet", &parked]);
        if !kept.is_empty() {
            self.git(&["update-ref", "-d", &format!("refs/parked-from/{kept}")]);
        }
        self.git(&["update-ref", "-d", &parked]);
    }

    pub(crate) fn left_queue(
        &self,
        folder: &str,
        title: &str,
        went: &Result<String, Error>,
    ) -> bool {
        let Err(why) = went else {
            return true;
        };
        self.say(&format!("  {why}"));
        !matches!(why, Error::Refused(_)) && self.q.listed(folder, title) == Some(false)
    }

    pub(crate) fn park_refused_part(&self, part: &RefusedPart) -> bool {
        let files = PartFiles::new(&self.q.tools, part.folder, part.title);
        let Some(kept) = files.set_aside(part.n, part.file) else {
            return false;
        };
        let note = format!(
            "part {}'s new words were refused: {}; the words are kept in {}; its commit {} is on main: put the words in, then unpark",
            part.n,
            part.why.split_whitespace().collect::<Vec<_>>().join(" "),
            kept.display(),
            short(part.sha)
        );
        if let Err(why) = self.queuedir(&["park", part.folder, part.name, &note]) {
            self.say(&format!("  {why}"));
            if matches!(why, Error::Refused(_)) {
                let _ = fs::rename(&kept, part.file);
                return false;
            }
        }
        self.drop_parked_ref(part.title);
        self.say(&format!(
            "  parked \"{}\": {note} (dev/queue/parked; the queue goes on)",
            part.title
        ));
        true
    }

    fn all_parts_committed(&self, title: &str, sha: &str, total: u32) -> bool {
        let head = parts::head_of(title);
        let limit = (total + 10).to_string();
        self.out(&["log", "-n", &limit, "--format=%s", sha])
            .lines()
            .filter_map(parts::part_said)
            .any(|(said_head, part_n, _)| said_head == head && part_n >= total)
    }
}

impl Clock for Real {
    fn sleep(&self, seconds: u64) {
        std::thread::sleep(Duration::from_secs(seconds));
    }

    fn seconds(&self) -> i64 {
        Timestamp::now().as_second()
    }

    fn tag_at(&self) -> Option<i64> {
        let tag = self.newest_tag();
        if tag.is_empty() {
            return None;
        }
        self.git(&["log", "-1", "--format=%ct", &tag])
            .stdout
            .trim()
            .parse()
            .ok()
    }

    fn gate_wait(&self) -> Option<i64> {
        let held: Option<serde_json::Value> = fs::read_to_string(self.state("gate-held.json"))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok());
        Freeze::gate_wait_in(held.as_ref(), &Zoned::now())
    }
}

impl CloudChecks for Real {
    fn cloud_checked(&self, sha: &str) -> bool {
        let full = self.out(&["rev-parse", sha]);
        let tree = self.out(&["rev-parse", &format!("{sha}^{{tree}}")]);
        if full.is_empty() || tree.is_empty() {
            return false;
        }
        let checked_ref = CiCheck::checked_ref_of(&full);
        let raw = self
            .git(&[
                "for-each-ref",
                "--format=%(parent)%00%(contents)%1e",
                "refs/remotes/origin/cloud/",
                &checked_ref,
            ])
            .stdout;
        let tips = CloudCheck::tips_from_refs(&raw);
        CloudCheck::trusts(&tips, &full, &tree)
    }

    fn ci_start(&self, sha: &str, stop: &dyn Fn() -> bool) -> CiStart<'_> {
        if !RealCi::has_github_origin(self) {
            return Err(NotStarted::Unavailable("no github origin".to_string()));
        }
        CiCheck::start(Box::new(RealCi::from(self, sha)), sha, stop)
    }
}

impl Git for Real {
    fn undoes_main(&self, sha: &str) -> UndoesMain {
        UndoesMain::check_repo(&|args| self.out(args), MAIN, sha)
    }

    fn fetch(&self) {
        self.quiet(&["fetch", "-q", "origin"]);
    }

    fn main_head(&self) -> String {
        self.out(&["rev-parse", MAIN])
    }

    fn subject(&self, sha: &str) -> String {
        self.out(&["log", "-1", "--format=%s", sha])
    }

    fn newest_tag(&self) -> String {
        newest_release(&mut Kept::default(), &self.q.branch.repo)
    }

    fn tag_out(&self, version: &str) -> bool {
        self.git(&[
            "ls-remote",
            "--exit-code",
            "--tags",
            "origin",
            &format!("refs/tags/{version}"),
        ])
        .ok()
    }

    fn changelog_at(&self, sha: &str) -> String {
        self.git(&["show", &format!("{sha}:CHANGELOG.md")]).stdout
    }

    fn shipped_since(&self, sha: &str) -> Vec<String> {
        let tag = self.newest_tag();
        let files = if tag.is_empty() {
            self.out(&["ls-tree", "-r", "--name-only", sha])
        } else {
            self.out(&["diff", "--name-only", &tag, sha])
        };
        files
            .lines()
            .filter(|path| ReleaseCut::ships(path))
            .map(String::from)
            .collect()
    }

    fn is_ancestor(&self, a: &str, b: &str) -> bool {
        self.git(&["merge-base", "--is-ancestor", a, b]).ok()
    }

    fn replay(&self, sha: &str) -> Replayed {
        let held = self.locked.borrow().is_some() || self.landing.borrow().is_some();
        let tree = self.replay_tree();
        {
            let mut tmp = self.shell();
            let out = tmp.replay_in(&tree, sha, MAIN, "", held);
            self.said.borrow_mut().extend(tmp.said.into_inner());
            out
        }
    }

    fn changed_in(&self, range: &str) -> Option<Vec<String>> {
        let diff = self.git(&["diff", "--name-only", range]);
        if !diff.ok() {
            self.say(&format!(
                "  git could not list the files of {range}: read as every file changed"
            ));
            return None;
        }
        Some(
            diff.stdout
                .lines()
                .filter(|l| !l.is_empty())
                .map(String::from)
                .collect(),
        )
    }

    fn push(&self, sha: &str) -> bool {
        self.quiet(&["push", "-q", "origin", &format!("{sha}:main")])
    }

    fn cut(&self, version: &str, sha: &str, _behind: bool) -> CutEnd {
        let folder = self.work.join("release").display().to_string();
        let run = Program::run_line(&self.q.tools);
        let tests = format!(
            "test \"$(git rev-parse HEAD)\" = {sha} && {run} docs-pictures {folder} --version {version}"
        );
        self.run_release_script(version, sha, &[version, "--at-head"], Some(&tests))
    }
}

impl HandRefusal for Real {
    fn on_main(&self, sha: &str) -> bool {
        self.fetch();
        self.is_ancestor(sha, MAIN)
    }

    fn rebase_stopped(&self, sha: &str) -> Option<String> {
        let full = self.out(&["rev-parse", &format!("{sha}^{{commit}}")]);
        let listed = self.out(&["worktree", "list", "--porcelain"]);
        let mut tree = "";
        for line in listed.lines() {
            if let Some(path) = line.strip_prefix("worktree ") {
                tree = path;
            } else if line.strip_prefix("HEAD ") == Some(full.as_str()) {
                let dir =
                    self.q
                        .branch
                        .run(Path::new(tree), &["rev-parse", "--absolute-git-dir"], "");
                let dir = Path::new(dir.stdout.trim());
                if dir.join("rebase-merge").exists() || dir.join("rebase-apply").exists() {
                    return Some(tree.to_string());
                }
            }
        }
        None
    }
}

impl DraftRelease for Real {
    fn release_state(&self, version: &str) -> ReleaseState {
        if version.is_empty() {
            return ReleaseState::Published;
        }
        let repo = match Repo::from_git(&self.q.branch.repo) {
            Ok(repo) => repo,
            Err(why) => return ReleaseState::Unknown(why.to_string()),
        };
        Self::inspect_release_state(&Github::new(), &repo, version)
    }

    fn resume_draft(&self, version: &str) -> CutEnd {
        self.run_release_script(version, version, &[version, "--resume"], None)
    }
}

impl Real {
    pub fn inspect_release_state(gh: &Github, repo: &Repo, version: &str) -> ReleaseState {
        match GithubRelease::inspect_optional(gh, repo, version) {
            Ok(Some(view)) if !view.draft => ReleaseState::Published,
            Ok(Some(_) | None) => ReleaseState::Unpublished,
            Err(why) => ReleaseState::Unknown(why.to_string()),
        }
    }

    pub fn github_builds_release(&self) -> bool {
        self.github_builds_release_with(|| ActionsApi::new().variable(releasebuild::SWITCH))
    }

    pub fn github_builds_release_with(
        &self,
        switch: impl FnOnce() -> Result<Option<String>, Error>,
    ) -> bool {
        if std::env::var("PR_WATCH_LOCAL_REMOTES_ONLY").ok().as_deref() == Some("1") {
            return false;
        }
        let Ok(repo) = Repo::from_git(&self.q.branch.repo) else {
            return false;
        };
        if repo.host != HOST || repo.slug != COPY {
            return false;
        }
        matches!(switch(), Ok(Some(value)) if value == "on")
    }

    fn run_release_script(
        &self,
        version: &str,
        rev: &str,
        args: &[&str],
        release_tests: Option<&str>,
    ) -> CutEnd {
        let rel = self.work.join("release");
        let log = self.release_log(version);
        let _ = fs::create_dir_all(DevHome::of(&self.q.tools).join("sessions"));
        let Ok(file) = fs::File::create(&log) else {
            return CutEnd::Failed;
        };
        let Ok(errors) = file.try_clone() else {
            return CutEnd::Failed;
        };
        let on_github = (self.release_on_github)(self);
        let _slot = (!on_github).then(|| {
            let first = Cargo::slots_in(&self.cargo)[0].clone();
            self.take_slot(
                &first,
                &format!("release {version}"),
                "cuts the release",
                None,
            )
        });
        if !rel.is_dir() {
            self.add_detached_tree(&rel, rev);
        }
        if self
            .q
            .branch
            .run(
                &rel,
                &["checkout", "-q", "-f", "-B", "release-cut", rev],
                "",
            )
            .ok()
        {
            self.q
                .branch
                .run(&rel, &["branch", "-q", "--set-upstream-to=origin/main"], "");
        }
        let mut script = Command::new(rel.join("bin/release.sh"));
        script.args(args);
        script
            .current_dir(&rel)
            .stdin(Stdio::null())
            .stdout(file)
            .stderr(errors);
        Process::own_env(&mut script);
        if on_github {
            script.env_remove(Process::SLOT_HELD);
        }
        let (tools, run) = (self.q.tools.display(), Program::run_line(&self.q.tools));
        script
            .env("PRW_DEV", Program::of(&self.q.tools))
            .env("SHIP_LOCK_FOR", format!("the runner's release {version}"))
            .env("GIT_CONFIG_COUNT", "2")
            .env("GIT_CONFIG_KEY_0", "core.attributesFile")
            .env(
                "GIT_CONFIG_VALUE_0",
                format!("{tools}/runner/changelog.attributes"),
            )
            .env("GIT_CONFIG_KEY_1", "merge.changelog.driver")
            .env(
                "GIT_CONFIG_VALUE_1",
                format!("{run} changelog-merge %O %A %B"),
            );
        if let Some(tests) = release_tests {
            script.env("RELEASE_TESTS", tests);
        }
        match script.status() {
            Ok(status) if status.success() => CutEnd::Released,
            Ok(status) if status.code() == Some(SCAN_STOPPED_EXIT) => {
                let said = fs::read_to_string(&log)
                    .ok()
                    .and_then(|text| {
                        text.lines()
                            .rev()
                            .map(str::trim)
                            .find(|line| !line.is_empty())
                            .map(String::from)
                    })
                    .unwrap_or_else(|| "it said nothing".to_string());
                CutEnd::ScanStopped(said)
            }
            _ => CutEnd::Failed,
        }
    }
}

impl ShipQueue for Real {
    fn queue_parked(&self, names: &[String], why: &str, build: &str) -> ParkOutcome {
        let folder = self.lane.folder.clone();
        let Some(name) = names
            .iter()
            .find_map(|n| self.q.find(&folder, n, "queued", false))
        else {
            return ParkOutcome::NotFound;
        };
        let title = self.q.title_in(&folder, &name, "queued");
        let slug = slug_of(&title);
        let note = if build == "-" {
            why.to_string()
        } else {
            format!("{why}; its build is refs/parked/{slug} ({build})")
        };
        let note = if folder == "tests" {
            format!("{note}; the maintainer decides")
        } else {
            note
        };
        match queuedir::run_on(
            &self.q,
            &["park".to_string(), folder.clone(), name.clone(), note],
        ) {
            Ok(_) => ParkOutcome::Parked { title, slug },
            Err(refused @ Error::Refused(_)) => ParkOutcome::Refused(refused.to_string()),
            Err(why) => {
                if self.q.find(&folder, &name, "parked", true).is_some() {
                    self.say(&format!("  {why}"));
                    ParkOutcome::Parked { title, slug }
                } else {
                    ParkOutcome::Refused(why.to_string())
                }
            }
        }
    }

    fn mark_parked(&self, slug: &str, sha: &str) {
        self.git(&["update-ref", &format!("refs/parked/{slug}"), sha]);
    }

    fn queued_as(&self, folder: &str, title: &str) -> bool {
        self.q.exact(folder, title).len() == 1
    }

    fn not_last_part(&self, folder: &str, title: &str, ahead: u32) -> bool {
        let names = self.q.exact(folder, title);
        let [name] = names.as_slice() else {
            return false;
        };
        let words = self.words(folder, name).unwrap_or_default();
        let part = PartFiles::new(&self.q.tools, folder, title).text(Parts::hand(&words) + ahead);
        if part.is_empty() {
            Parts::not_last_after(&words, ahead)
        } else {
            Parts::more(&part)
        }
    }

    fn queue_done(&self, folder: &str, title: &str, sha: &str) -> String {
        if Lane::hand_pid(folder).is_some() {
            return String::new();
        }
        let names = self.q.exact(folder, title);
        let [name] = names.as_slice() else {
            let why = if names.is_empty() {
                "no queued item has that title".to_string()
            } else {
                format!("{} queued items have that title", names.len())
            };
            self.say(&format!("  could not mark {title} done: {why}"));
            return String::new();
        };
        let words = self.words(folder, name).unwrap_or_default();
        let (files, n) = (
            PartFiles::new(&self.q.tools, folder, title),
            Parts::hand(&words),
        );
        let mut done_title = title.to_string();
        if let Some(part) = files.of(n) {
            let text = fs::read_to_string(&part).unwrap_or_default();
            if let Err(refused) = QueueBy::as_runner(|| {
                self.queuedir(&["replace", folder, name, &part.display().to_string()])
            }) {
                self.say(&format!("  {refused}"));
                if let Error::Refused(why) = &refused {
                    let parked = self.park_refused_part(&RefusedPart {
                        folder,
                        name,
                        title,
                        file: &part,
                        n,
                        why,
                        sha,
                    });
                    return if parked {
                        String::new()
                    } else {
                        "the queue folder refused the part's new words (see queue.log)".to_string()
                    };
                }
            }
            files.remove(n);
            if Parts::more(&text) {
                self.drop_parked_ref(title);
                return String::new();
            }
            let renamed = crate::queue::text::title_of_text(&text);
            if !renamed.is_empty() {
                done_title = renamed;
            }
        } else if Parts::not_last(&words)
            && !parts::parts_of(&words)
                .and_then(|p| p.total)
                .is_some_and(|total| self.all_parts_committed(title, sha, total))
        {
            self.drop_parked_ref(title);
            self.say(&format!(
                "  '{title}' has parts left and its build wrote no part text: it stays queued"
            ));
            return String::new();
        }
        let went = self.queuedir(&["done", folder, name, &short(sha)]);
        if self.left_queue(folder, &done_title, &went) {
            self.drop_parked_ref(title);
            String::new()
        } else {
            "the queue folder did not take it (see queue.log)".to_string()
        }
    }
    fn queued_now(&self, folder: &str) -> Option<Vec<String>> {
        let fetched = files::with_lock(&self.state("queue-folder.lock.d"), || {
            let remote = self.q.branch.queue_remote();
            self.q.branch.git(&["fetch", "-q", remote, BRANCH])
        });
        if !fetched.is_ok_and(|fetch| fetch.ok()) {
            return None;
        }
        let listed = self.q.branch.git(&[
            "ls-tree",
            "--name-only",
            &self.q.branch.pushed_ref(),
            &format!("{folder}/"),
        ]);
        if !listed.ok() {
            return None;
        }
        let pushed: Vec<String> = self
            .flight(folder)
            .filter(|f| f.pushed)
            .map_or(vec![], |f| {
                f.titles
                    .iter()
                    .flat_map(|t| self.q.exact(folder, t))
                    .collect()
            });
        let stems = listed
            .stdout
            .lines()
            .filter(|name| {
                Path::new(name)
                    .extension()
                    .is_some_and(|e| e == "item" || e == "json")
            })
            .filter_map(|name| {
                let file = name.rsplit('/').next()?;
                Some(file.rsplit_once('.')?.0.to_string())
            });
        Some(stems.filter(|id| !pushed.contains(id)).collect())
    }

    fn unmet_needs(&self, folder: &str) -> Vec<String> {
        let queue = &self.q.pairs.root;
        let mut kept = Kept::default();
        let found: Vec<_> = items::folder(&mut kept, queue, folder)
            .rows
            .into_iter()
            .map(|(item, ..)| item)
            .collect();
        if !found.iter().any(|item| !item.needs.is_empty()) {
            return vec![];
        }
        let known = known(&mut kept, queue);
        let done = |id: &str| known.get(id).is_some_and(|(_, at)| *at == At::Done);
        found
            .into_iter()
            .filter(|item| {
                !parts::unmet(&item.needs, done, |id| {
                    text_in(&mut kept, queue, &known, id)
                })
                .is_empty()
            })
            .map(|item| item.id)
            .collect()
    }

    fn held_by_hand(&self, folder: &str) -> Vec<String> {
        let state = DevHome::of(&self.q.tools).join("state");
        let mut kept = Kept::default();
        let found: Vec<_> = items::folder(&mut kept, &self.q.pairs.root, folder)
            .rows
            .into_iter()
            .map(|(item, ..)| item)
            .collect();
        let paused = Holds::shown(&state).paused;
        if paused.contains_key(ALL) || paused.contains_key(&id_of(folder)) {
            return found.into_iter().map(|item| item.id).collect();
        }
        let mark = LaneMark::pause_here(&state, folder);
        let mark = mark.trim();
        let turn = Order::saved_turn(&mut kept, &state, folder);
        let picks = Order {
            items: &found,
            turn,
            now: Timestamp::now(),
        }
        .picks();
        let at = picks
            .iter()
            .position(|&i| !mark.is_empty() && found[i].id == mark);
        at.map_or(vec![], |at| {
            picks[at..].iter().map(|&i| found[i].id.clone()).collect()
        })
    }

    fn freeze(&self, folder: &str) -> Option<Vec<String>> {
        let record: Value =
            serde_json::from_str(&fs::read_to_string(self.freeze_file(folder)).ok()?).ok()?;
        record.get("freeze")?.as_array().map(|ids| {
            ids.iter()
                .filter_map(|id| id.as_str().map(String::from))
                .collect()
        })
    }

    fn keep_freeze(&self, folder: &str, ids: &[String]) {
        let _ = files::update_record(&self.freeze_file(folder), |record| {
            record.insert("freeze".into(), ids.into());
        });
    }

    fn mark_high(&self, folder: &str, ids: &[String]) {
        let q = &self.q;
        let priorities = Priorities::of(q);
        let _ = priorities.locked(|| {
            for id in ids {
                if let Ok(title) = priorities.put(Priority::High, folder, id, "release") {
                    priorities.say(Priority::High, folder, &title, "the release");
                }
            }
            q.branch.save("priority high: the release's fixes")
        });
    }

    fn queue_failures(
        &self,
        sha: &str,
        log: &str,
        failed: &[String],
        found: Found,
    ) -> super::queue::QueuedFailures {
        let tag = format!("main {}", short(sha));
        let queued = Failed::queue_bugs(
            &mut testsjob::world::Real::at(&self.q.tools),
            &tag,
            sha,
            log,
            failed,
            found,
        );
        let tests: Vec<String> = failed.iter().map(|line| Failed::of(line).test).collect();
        let ids = self
            .q
            .pairs
            .in_dir("tests")
            .into_iter()
            .filter(|item| {
                let text = text_of(item, &self.q.pairs.md(item));
                tests.iter().any(|test| Failed::matches_text(test, &text))
            })
            .map(|item| item.id)
            .collect();
        super::queue::QueuedFailures {
            ids,
            skipped: queued.skipped,
        }
    }

    fn parked_text(&self, folder: &str, id: &str) -> Option<(String, String)> {
        let item = self
            .q
            .pairs
            .in_dir(&format!("parked/{folder}"))
            .into_iter()
            .find(|item| item.id == id)?;
        Some((item.title.clone(), text_of(&item, &self.q.pairs.md(&item))))
    }

    fn queued_text(&self, folder: &str, id: &str) -> Option<(String, String)> {
        let item = self
            .q
            .pairs
            .in_dir(folder)
            .into_iter()
            .find(|item| item.id == id)?;
        Some((item.title.clone(), text_of(&item, &self.q.pairs.md(&item))))
    }
}

impl super::queue::Topics for Real {
    fn write_topic(&self, name: &str, text: &str) -> bool {
        let file = DevHome::of(&self.q.tools)
            .join("topics")
            .join(format!("{name}.md"));
        let _ = fs::create_dir_all(DevHome::of(&self.q.tools).join("topics"));
        let made = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(file);
        made.and_then(|mut file| file.write_all(text.as_bytes()))
            .is_ok()
    }

    fn append_topic(&self, name: &str, text: &str) -> bool {
        let file = DevHome::of(&self.q.tools)
            .join("topics")
            .join(format!("{name}.md"));
        let opened = fs::OpenOptions::new().append(true).open(file);
        opened
            .and_then(|mut file| file.write_all(text.as_bytes()))
            .is_ok()
    }
}

impl LandingTurn for Real {
    fn enter(&self, what: &str, next: &str) {
        self.take_lock(&self.state(LANDING), what, next, None);
        *self.landing.borrow_mut() = Some((what.to_string(), next.to_string()));
    }

    fn leave(&self) {
        if self.landing.borrow_mut().take().is_some() {
            let _ = fs::remove_dir_all(self.state(LANDING));
        }
    }
}

impl CutLock for Real {
    fn take_cut(&self) -> Result<(), RunsSince> {
        let lock = self.state(CUT);
        if TryLock::take(&lock) {
            return Ok(());
        }
        let since = fs::metadata(lock.join("pid"))
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| Timestamp::try_from(t).ok())
            .map_or_else(|| "earlier".to_string(), Lines::hm);
        Err(RunsSince(since))
    }

    fn free_cut(&self) {
        TryLock::free(&self.state(CUT));
    }

    fn hold_past_stop(&self, what: &str, next: &str) {
        let lock = self.state(LOCK);
        let kind = Self::lock_kind(&lock);
        self.take_any(&[lock], kind, what, next, None, OnStop::KeepWaiting);
        *self.locked.borrow_mut() = Some((what.to_string(), next.to_string()));
    }
}

impl ScanStop for Real {
    fn scan_pause(&self, why: &str) -> Result<(), Error> {
        let stamp = jiff::Zoned::now().strftime("%Y-%m-%dT%H:%M:%S").to_string();
        let pause = crate::control::holds::Pause {
            at: stamp,
            why: why.trim().to_string(),
            by_scan: true,
        };
        crate::control::holds::Holds::set(
            &DevHome::of(&self.q.tools).join("state"),
            crate::control::holds::Kind::Paused,
            "release",
            &pause.value(),
        )
    }

    fn lift_scan_pause(&self) {
        let state = DevHome::of(&self.q.tools).join("state");
        if crate::control::holds::Holds::read(&state)
            .ok()
            .and_then(|holds| holds.paused.get("release").map(|p| p.by_scan))
            .unwrap_or(false)
        {
            if let Err(why) = crate::control::holds::Holds::set_text(
                &state,
                crate::control::holds::Kind::Paused,
                "release",
                "",
            ) {
                self.say(&format!("holds: release pause not saved: {why}"));
            }
        }
    }
}

impl SymbolsKeep for Real {
    fn keep_symbols(&self, version: &str) {
        let dev_home = DevHome::of(&self.q.tools);
        let source = self.work.join("release").join(symbols::BUILT);
        if let Err(why) = Symbols::keep(&dev_home, &source, version) {
            self.say(&format!("  symbols {version}: not kept ({why})"));
        }
    }
}

impl ShipRelease for Real {
    fn hold(&self, what: &str, next: &str) {
        self.take_lock(&self.state(LOCK), what, next, None);
        *self.locked.borrow_mut() = Some((what.to_string(), next.to_string()));
    }

    fn let_go(&self) {
        if self.locked.borrow_mut().take().is_some() {
            let _ = fs::remove_dir_all(self.state(LOCK));
        }
    }

    fn say(&self, line: &str) {
        Self::line_out(&self.q.tools, &self.lane.tag, line, self.loud);
        self.said.borrow_mut().push(line.to_string());
    }

    fn shipped(&self, sha: &str) {
        if self.lane.is_hand() {
            return;
        }
        if let Err(why) = LaneMark::run(
            &self.q.tools,
            &[
                self.lane.marks.clone(),
                "shipped".to_string(),
                sha.to_string(),
            ],
        ) {
            self.say(&format!("  the last shipped sha was not kept: {why}"));
        }
    }

    fn kind_left(&self) -> String {
        fs::read_to_string(self.state(KIND))
            .unwrap_or_default()
            .trim()
            .to_string()
    }

    fn keep_kind(&self, kind: &str) {
        let _ = if kind.is_empty() {
            fs::remove_file(self.state(KIND)).is_ok()
        } else {
            files::put_unique(&self.state(KIND), &format!("{kind}\n")).is_ok()
        };
    }

    fn keep_failed(&self, version: &str) -> String {
        ReleaseCut::keep_failed(&self.release_log(version), jiff::Timestamp::now())
            .display()
            .to_string()
    }

    fn mac_waits(&self) -> Result<Vec<MacWait>, Error> {
        MacWait::list_of(&Prw::ask(
            &Prw::path(&self.q.tools),
            &["mac-waits", "--json"],
            ASK_LIMIT,
        )?)
    }

    fn wait_for_source(&self) -> bool {
        let (held, door) = (self.locked.borrow().clone(), self.landing.borrow().clone());
        self.let_go();
        self.leave();
        loop {
            Clock::sleep(self, ROOM_LOOK);
            if StopAll::stops_now(&fs::read_to_string(self.state(STOPPED)).unwrap_or_default()) {
                return false;
            }
            let (tools, lane) = (
                self.q.tools.clone(),
                Lane::state_of(&self.lane.env).to_string(),
            );
            if GateAsk::has_room_at(&tools, &lane, &mut |line| ShipRelease::say(self, line)) {
                break;
            }
        }
        if let Some((what, next)) = door {
            self.enter(&what, &next);
        }
        if let Some((what, next)) = held {
            self.hold(&what, &next);
        }
        true
    }

    fn cargo_steps(
        &self,
        sha: &str,
        checks: &Checks,
        steps: Steps,
        wait: SlotWait,
    ) -> Option<(CargoEnd, String)> {
        let log = self.log_of(steps.log(), sha);
        self.fix_tree(sha)
            .then(|| (self.run_cargo(sha, &log, checks, steps, wait), log))
    }

    fn flight(&self, folder: &str) -> Option<Flight> {
        serde_json::from_str(&fs::read_to_string(self.flight_file(folder)).ok()?).ok()
    }

    fn set_flight(&self, folder: &str, record: Option<&Flight>) {
        if Lane::hand_pid(folder).is_some() {
            return;
        }
        let file = self.flight_file(folder);
        let _ = match record.and_then(|r| serde_json::to_string(r).ok()) {
            Some(line) => files::put_unique(&file, &format!("{line}\n")).is_ok(),
            None => fs::remove_file(file).is_ok(),
        };
    }

    fn suite(&self, sha: &str) -> Suite {
        testsjob::world::Real::at(&self.q.tools).release_suite(sha)
    }

    fn test_passes(&self, sha: &str, tests: &[String]) -> bool {
        testsjob::world::Real::at(&self.q.tools).test_passes(sha, tests)
    }
}

impl DevParts for Real {
    fn dev_parts(&self, sha: &str, parts: &[&str]) -> DevEnd {
        if !self.fix_tree(sha) {
            return DevEnd::NoFolder;
        }
        DevChecks {
            ship: self,
            dev: &self.fix().join("dev"),
            sha,
            log: Path::new(&self.log_of("dev", sha)),
            program: &|| Program::part(&self.q.tools),
        }
        .run(parts, false)
    }
}

impl ShipJoins for Real {
    fn joined(&self, title: &str) -> Option<String> {
        Joined::of(&DevHome::of(&self.q.tools).join("state"), title)
    }

    fn add_joined(&self, title: &str, text: &str) {
        let _ = Joined::add(&DevHome::of(&self.q.tools).join("state"), title, text);
    }

    fn drop_joined(&self, title: &str) {
        Joined::drop(&DevHome::of(&self.q.tools).join("state"), title);
    }

    fn close_joins(&self, title: &str) -> Option<String> {
        Joined::close(&DevHome::of(&self.q.tools).join("state"), title)
    }

    fn open_joins(&self, title: &str) {
        Joined::open(&DevHome::of(&self.q.tools).join("state"), title);
    }
}

impl ShipWorld for Real {
    fn is_commit(&self, sha: &str) -> bool {
        (4..=40).contains(&sha.len())
            && sha.bytes().all(|b| b.is_ascii_hexdigit())
            && self
                .git(&["cat-file", "-e", &format!("{sha}^{{commit}}")])
                .ok()
    }

    fn changed(&self, sha: &str) -> Option<Vec<String>> {
        let diff = self.git(&["diff", "--name-only", &format!("{MAIN}...{sha}")]);
        diff.ok().then(|| {
            diff.stdout
                .lines()
                .filter(|l| !l.is_empty())
                .map(String::from)
                .collect()
        })
    }

    fn file_at(&self, sha: &str, path: &str) -> Option<String> {
        let shown = self.git(&["show", &format!("{sha}:{path}")]);
        shown.ok().then_some(shown.stdout)
    }

    fn parse(&self, path: &str, text: &str) -> Parsed {
        Parsed::of_file(path, text, Duration::from_secs(PARSE_SECONDS))
    }

    fn write(&self, path: &str, text: &str) {
        let _ = Path::new(path).parent().map(fs::create_dir_all);
        let _ = fs::write(path, text);
    }

    fn log_of(&self, kind: &str, sha: &str) -> String {
        DevHome::of(&self.q.tools)
            .join("sessions")
            .join(format!("{kind}-{}.log", short(sha)))
            .display()
            .to_string()
    }

    fn fix_tree(&self, sha: &str) -> bool {
        let fix = self.fix();
        match self
            .q
            .branch
            .keep_work(&fix, "fix", "Left in the fix folder")
        {
            Ok(Some(branch)) => self.say(&format!(
                "kept what the fix folder had uncommitted: branch {branch}"
            )),
            Ok(None) => {}
            Err(why) => self.say(&format!(
                "could not keep what the fix folder had uncommitted ({why}): wiped all the same"
            )),
        }
        self.tree_at(&fix, sha) && self.q.branch.run(&fix, &CLEAN_IGNORED, "").ok()
    }

    fn cargo(&self, sha: &str, log: &str, checks: &Checks, steps: Steps) -> Vec<String> {
        match self.run_cargo(sha, log, checks, steps, SlotWait::Block) {
            CargoEnd::Ran(bad) => bad,
            CargoEnd::Skipped => vec![],
        }
    }

    fn base_commits(&self, sha: &str) -> Vec<Commit> {
        let log = self.out(&[
            "log",
            "--reverse",
            "--format=%H %s",
            &format!("{MAIN}..{sha}"),
        ]);
        let commit = |line: &str| {
            line.split_once(' ').map(|(sha, subject)| Commit {
                sha: sha.to_string(),
                subject: subject.to_string(),
            })
        };
        log.lines().filter_map(commit).collect()
    }

    fn names_item(&self, subject: &str) -> bool {
        self.q
            .items_in("queued", &self.lane.folder)
            .iter()
            .any(|item| same_title(&item.title, subject))
    }

    fn item_text(&self, title: &str) -> ItemText {
        let names = self.q.exact(&self.lane.folder, title);
        match names.as_slice() {
            [name] => match self.words(&self.lane.folder, name) {
                Some(text) => ItemText::Text(text),
                None => ItemText::Unreadable,
            },
            [] => {
                if self.q.listed(&self.lane.folder, title) == Some(false) {
                    ItemText::Gone
                } else {
                    ItemText::Unreadable
                }
            }
            _ => ItemText::Unreadable,
        }
    }

    fn item_done(&self, title: &str, sha: &str) -> bool {
        let shas = self.q.shipped_shas(&self.lane.folder, title);
        if shas.is_empty() {
            return false;
        }
        let cherry = self.out(&["cherry", MAIN, sha]);
        shas.iter().any(|done| sha.starts_with(done.as_str()))
            || (!cherry.is_empty() && !cherry.contains('+'))
    }

    fn parked_slug(&self, title: &str) -> Option<String> {
        self.q
            .find(&self.lane.folder, title, "parked", true)
            .map(|_| slug_of(title))
    }

    fn bugs_queued(&self) -> Option<usize> {
        if std::env::var("LIFTED").is_ok_and(|lifted| lifted == "1") {
            return Some(0);
        }
        Freeze::count(self, "bugs")
    }

    fn fix_session(
        &self,
        prompt: &str,
        retry: bool,
        sha: &str,
        title: &str,
        seen: Option<&str>,
    ) -> SessionEnd {
        let _wait = tracing::info_span!("wait", "for" = "fix", sha = short(sha), retry).entered();
        let dir = Process::temp_dir("pr-watch-fix");
        let (end, over) = (dir.join("end.json"), dir.join("over"));
        let mut part = self.own_part(&["session", "fix"]);
        part.arg(&self.q.branch.repo)
            .arg(&end)
            .arg(self.filled(prompt));
        part.args(retry.then_some("--retry"))
            .arg("--over")
            .arg(&over);
        if !title.is_empty() {
            part.args(["--item", title]);
        }
        if !self.answer.is_empty() {
            part.args(["--started", &self.answer]);
        }
        part.env("PRW_SESSION_LOOP", std::process::id().to_string());
        let look = || {
            if !over.exists() && Flight::item_ended(self, sha, title, seen).is_some() {
                let _ = fs::write(&over, "");
            }
        };
        look();
        let status = part.spawn().ok().and_then(|mut child| loop {
            match Process::ended_within(&mut child, LOOK) {
                super::process::WaitEnd::Ended(ended) => break ended,
                super::process::WaitEnd::Running => look(),
            }
        });
        let json = fs::read_to_string(&end)
            .ok()
            .and_then(|text| serde_json::from_str::<Value>(&text).ok());
        let _ = fs::remove_dir_all(&dir);
        match json.filter(|_| status.is_some_and(|status| status.success())) {
            Some(json) => SessionEnd::of(&json),
            None => Process::give_up(&format!(
                "the fix session's part failed in prw-dev ({})",
                status
                    .and_then(|s| s.code())
                    .map_or("no exit status".to_string(), |code| code.to_string())
            )),
        }
    }
}
