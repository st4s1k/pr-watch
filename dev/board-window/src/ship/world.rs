use super::cargo::{Cargo, Checks, Run};
use super::clash::Clash;
use super::docs::Docs;
use super::flight::Flight;
use super::freeze::Freeze;
use super::hold::{LockWorld, Slot, Step};
use super::lane::Lane;
use super::leftovers::Leftovers;
use super::macwait::MacWait;
use super::parsed::{Parsed, PARSE_SECONDS};
use super::process::Process;
use super::prw::Prw;
use super::queueby::QueueBy;
use super::rebase::Rebase;
use super::release::ReleaseCut;
use super::sessionend::SessionEnd;
use super::suite::Suite;
use super::{short, Commit, Replayed, ShipWorld, World, MAIN};
use crate::buildsdisk::BuildsDisk;
use crate::cmds::devhome::DevHome;
use crate::cmds::docsweep::sweep;
use crate::cmds::lanemark::LaneMark;
use crate::cmds::targetsweep::TargetSweep;
use crate::cmds::testsweep::TestSweep;
use crate::cmds::{files, queuedir};
use crate::control::holds::{Holds, ALL};
use crate::control::start::STOPPED;
use crate::control::stop::StopAll;
use crate::control::{id_of, RealTmux, Tmux};
use crate::devchat::NAME as DEV_CHAT;
use crate::loops::gate::GateAsk;
use crate::program::Program;
use crate::queue::joined::Joined;
use crate::queue::pairs::Pairs;
use crate::queue::partfiles::PartFiles;
use crate::queue::priority::Priorities;
use crate::queue::ran::Ran;
use crate::queue::text::{slug_of, text_of};
use crate::queue::{Queue, BRANCH};
use crate::reader::holds::pause_id;
use crate::reader::itemcosts;
use crate::reader::items::{self, same_title, Priority};
use crate::reader::order::Order;
use crate::reader::parts::{self, Parts};
use crate::reader::queue::{known, text_in, At};
use crate::reader::testsjob::newest_release;
use crate::reader::Kept;
use crate::session::cmd::SessionCmd;
use crate::session::flags::Flags;
use crate::session::tell::Tell;
use crate::session::world::Real as SessionWorld;
use crate::session::{End, Opts, Texts};
use crate::testsjob;
use crate::testsjob::bugs::Failed;
use crate::testsjob::bugworld::Bugs;
use crate::Error;
use jiff::{Timestamp, Zoned};
use serde_json::Value;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

pub(crate) const LOCK: &str = ".ship.lock";
pub(crate) const KIND: &str = ".release-kind";
const ASK_LIMIT: Duration = Duration::from_secs(10);
const LOOK: Duration = Duration::from_secs(30);
const ROOM_LOOK: u64 = 60;
const DOCS_POLL_SECONDS: u64 = 30;
const DOCS_POLLS: u32 = 240;

pub struct Real {
    pub q: Queue,
    pub lane: Lane,
    pub work: PathBuf,
    pub home: PathBuf,
    pub draw: fn(&Real, &str, &str) -> bool,
    pub loud: bool,
    pub said: Vec<String>,
    pub answer: String,
    locked: Option<(String, String)>,
}

impl Real {
    pub fn on(q: Queue, lane: Lane) -> Real {
        let named = std::env::var_os("PR_WATCH_WORK")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from);
        let work = named.unwrap_or_else(|| {
            q.branch
                .repo
                .parent()
                .unwrap_or(&q.branch.repo)
                .join("pr-watch-work")
        });
        let work = fs::canonicalize(&work).unwrap_or(work);
        let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
        Real {
            q,
            lane,
            work,
            home,
            draw: Real::draw_again,
            loud: true,
            said: vec![],
            answer: String::new(),
            locked: None,
        }
    }

    pub(crate) fn mockup_part(&self, id: &str, brief: &str) -> Command {
        let end =
            crate::queue::pictures::Waits::end_file(&DevHome::of(&self.q.tools).join("state"), id);
        let repo = self.q.branch.repo.display().to_string();
        let end_path = end.display().to_string();
        self.own_part(&["session", "mockup", &repo, &end_path, brief])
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
        let env = |name: &str| std::env::var(name).unwrap_or_default();
        Real::on(
            Queue::at(tools),
            Lane::of(&env("LANE"), &env("BUILDER"), &env("WHO"), folder),
        )
    }

    pub(crate) fn say_disk_waits(&self) {
        let (tools, tag, loud) = (self.q.tools.clone(), self.lane.tag.clone(), self.loud);
        crate::buildsdisk::BuildsDisk::say_waits_through(move |line| {
            Self::line_out(&tools, &tag, line, loud);
        });
    }

    pub fn filled(&self, text: &str) -> String {
        let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
        Texts::fill(
            text,
            &self.q.tools,
            &SessionWorld::app_state_dir(&home),
            &self.work,
            &self.q.branch.repo,
        )
    }

    pub fn tell_dev(&self, text: &str) -> Option<String> {
        Tell::send(
            DEV_CHAT,
            text,
            &DevHome::of(&self.q.tools).join("state"),
            &files::claude_dir().join("sessions"),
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

    pub(crate) fn take_lock(&self, lock: &Path, what: &str, next: &str, log: Option<&Path>) {
        self.take_any(&[lock.to_path_buf()], what, next, log);
    }

    pub(crate) fn take_slot(
        &self,
        first: &Path,
        what: &str,
        next: &str,
        log: Option<&Path>,
    ) -> Slot {
        Slot(self.take_any(&Cargo::slots_beside(first), what, next, log))
    }

    fn take_any(&self, locks: &[PathBuf], what: &str, next: &str, log: Option<&Path>) -> PathBuf {
        let _ = locks[0].parent().map(fs::create_dir_all);
        let stopped = self.state(crate::control::start::STOPPED);
        let (tools, tag, loud) = (&self.q.tools, &self.lane.tag, self.loud);
        let w = LockWorld {
            stopped: &|| fs::read_to_string(&stopped).unwrap_or_default(),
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
        };
        w.hold_any(
            locks,
            &std::process::id().to_string(),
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

    pub(crate) fn own_part(&self, words: &[&str]) -> Command {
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
        state.join(LaneMark::file_name(&state, folder))
    }

    fn flight_file(&self, folder: &str) -> PathBuf {
        self.state(&format!("shipping-{folder}.json"))
    }

    fn ship_tree(&self) -> PathBuf {
        let ship = self.work.join("ship");
        if !ship.is_dir() {
            self.git(&[
                "worktree",
                "add",
                "-q",
                "--detach",
                &ship.display().to_string(),
                MAIN,
            ]);
        }
        self.q.branch.run(&ship, &["rebase", "--abort"], "");
        self.q.branch.run(&ship, &["reset", "-q", "--hard"], "");
        ship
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

    fn clash_flags(&self, held: bool) -> Flags {
        Flags {
            held: held.then(|| self.state(LOCK).display().to_string()),
            ..Flags::default()
        }
    }

    pub(crate) fn replay_in(
        &mut self,
        dir: &Path,
        sha: &str,
        onto: &str,
        from: &str,
        held: bool,
    ) -> Replayed {
        let (tools, repo, flags) = (
            self.q.tools.clone(),
            self.q.branch.repo.clone(),
            self.clash_flags(held),
        );
        let folder = self.lane.folder.clone();
        let title = Flight::record_of(self, &folder, sha)
            .and_then(|record| record.titles.into_iter().next())
            .unwrap_or_default();
        let mut waits = false;
        let mut session = |task: &str, label: &str| {
            let end = QueueBy::as_no_runner(|| {
                SessionCmd::start_as(&tools, &repo, task, label, Opts::default(), flags.clone())
            });
            if !title.is_empty() {
                itemcosts::rebased_now(&tools, &folder, &title, &end.answer);
            }
            waits |= end.waits();
            end
        };
        match self.replay_with(dir, sha, onto, from, &mut session) {
            _ if waits => Replayed::WaitsForSource,
            moved if moved.is_empty() => Replayed::Failed,
            moved => Replayed::On(moved),
        }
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
                .map(|word| word.to_string())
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
        self.git(&[
            "worktree",
            "add",
            "-q",
            "--detach",
            &dir.display().to_string(),
            sha,
        ])
        .ok()
    }

    fn flaky(&mut self, sha: &str, tests: &[String]) {
        let lines: Vec<String> = tests
            .iter()
            .map(|test| {
                format!(
                    "FAIL {}: failed in the full run, passed alone",
                    test.replacen(' ', "::", 1)
                )
            })
            .collect();
        Failed::queue_flakes(&mut Bugs(self), sha, &lines);
    }

    fn not_done_item(&self, paths: &str, id: &str) -> Option<(String, Vec<String>)> {
        let file = format!("{id}.json");
        let rel = paths.lines().find(|p| {
            !p.starts_with("done/")
                && !p.starts_with("items/")
                && p.rsplit('/').next() == Some(file.as_str())
        })?;
        let json: Value =
            serde_json::from_str(&self.out(&["show", &format!("origin/{BRANCH}:{rel}")])).ok()?;
        let needs = json["needs"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default();
        Some((json["lane"].as_str()?.to_string(), needs))
    }
}

impl World for Real {
    fn hold(&mut self, what: &str, next: &str) {
        self.take_lock(&self.state(LOCK), what, next, None);
        self.locked = Some((what.to_string(), next.to_string()));
    }

    fn let_go(&mut self) {
        if self.locked.take().is_some() {
            let _ = fs::remove_dir_all(self.state(LOCK));
        }
    }

    fn fetch(&mut self) {
        self.quiet(&["fetch", "-q", "origin"]);
    }

    fn main_head(&mut self) -> String {
        self.out(&["rev-parse", MAIN])
    }

    fn say(&mut self, line: &str) {
        Self::line_out(&self.q.tools, &self.lane.tag, line, self.loud);
        self.said.push(line.to_string());
    }

    fn sleep(&mut self, seconds: u64) {
        std::thread::sleep(Duration::from_secs(seconds));
    }

    fn subject(&mut self, sha: &str) -> String {
        self.out(&["log", "-1", "--format=%s", sha])
    }

    fn queue_parked(
        &mut self,
        names: &[String],
        why: &str,
        build: &str,
    ) -> Option<(String, String)> {
        let folder = self.lane.folder.clone();
        let name = names
            .iter()
            .find_map(|n| self.q.find(&folder, n, "queued", false))?;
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
        match queuedir::run_on(&self.q, &["park".to_string(), folder, name, note]) {
            Ok(_) => Some((title, slug)),
            Err(refused) => {
                self.say(&format!("  {refused}"));
                None
            }
        }
    }

    fn mark_parked(&mut self, slug: &str, sha: &str) {
        self.git(&["update-ref", &format!("refs/parked/{slug}"), sha]);
    }

    fn shipped(&mut self, sha: &str) {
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

    fn newest_tag(&mut self) -> String {
        newest_release(&self.q.branch.repo)
    }

    fn changelog_at(&mut self, sha: &str) -> String {
        self.git(&["show", &format!("{sha}:CHANGELOG.md")]).stdout
    }

    fn shipped_since(&mut self, sha: &str) -> Vec<String> {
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

    fn kind_left(&mut self) -> String {
        fs::read_to_string(self.state(KIND))
            .unwrap_or_default()
            .trim()
            .to_string()
    }

    fn keep_kind(&mut self, kind: &str) {
        let _ = if kind.is_empty() {
            fs::remove_file(self.state(KIND))
        } else {
            fs::write(self.state(KIND), format!("{kind}\n"))
        };
    }

    fn cut(&mut self, version: &str, sha: &str) -> bool {
        let lock = self.state(LOCK);
        if fs::read_to_string(lock.join("pid"))
            .is_ok_and(|pid| pid.trim() == std::process::id().to_string())
        {
            let _ = fs::write(
                lock.join("for"),
                format!(
                    "{}\n",
                    LockWorld::note_of(&self.lane.who, &format!("release {version}"))
                ),
            );
        }
        let rel = self.work.join("release");
        let folder = rel.display().to_string();
        if !rel.is_dir() {
            self.git(&["worktree", "add", "-q", "--detach", &folder, sha]);
        }
        if self
            .q
            .branch
            .run(&rel, &["checkout", "-q", "-B", "release-cut", sha], "")
            .ok()
        {
            self.q
                .branch
                .run(&rel, &["branch", "-q", "--set-upstream-to=origin/main"], "");
        }
        let log = self.release_log(version);
        let _ = fs::create_dir_all(DevHome::of(&self.q.tools).join("sessions"));
        let Ok(file) = fs::File::create(&log) else {
            return false;
        };
        let Ok(errors) = file.try_clone() else {
            return false;
        };
        let first = Cargo::slots_in(&Cargo::home())[0].clone();
        let _slot = self.take_slot(
            &first,
            &format!("release {version}"),
            "cuts the release",
            None,
        );
        let mut script = Command::new(rel.join("bin/release.sh"));
        script
            .arg(version)
            .current_dir(&rel)
            .stdin(Stdio::null())
            .stdout(file)
            .stderr(errors);
        Process::own_env(&mut script);
        script.env(
            "RELEASE_TESTS",
            format!("test \"$(git rev-parse HEAD)\" = {sha}"),
        );
        script.status().is_ok_and(|s| s.success())
    }

    fn keep_failed(&mut self, version: &str) -> String {
        ReleaseCut::keep_failed(&self.release_log(version), jiff::Timestamp::now())
            .display()
            .to_string()
    }

    fn mac_waits(&mut self) -> Result<Vec<MacWait>, Error> {
        MacWait::list_of(&Prw::ask(
            &Prw::path(&self.q.tools),
            &["mac-waits", "--json"],
            ASK_LIMIT,
        )?)
    }

    fn is_ancestor(&mut self, a: &str, b: &str) -> bool {
        self.git(&["merge-base", "--is-ancestor", a, b]).ok()
    }

    fn replay(&mut self, sha: &str) -> Replayed {
        let ship = self.ship_tree();
        self.replay_in(&ship, sha, MAIN, "", true)
    }

    fn wait_for_source(&mut self) -> bool {
        let Some((what, next)) = self.locked.clone() else {
            return true;
        };
        self.let_go();
        loop {
            World::sleep(self, ROOM_LOOK);
            if StopAll::stops_now(&fs::read_to_string(self.state(STOPPED)).unwrap_or_default()) {
                return false;
            }
            let (tools, lane) = (
                self.q.tools.clone(),
                Lane::state_of(&self.lane.env).to_string(),
            );
            if GateAsk::has_room_at(&tools, &lane, &mut |line| World::say(self, line)) {
                break;
            }
        }
        self.hold(&what, &next);
        true
    }

    fn changed_in(&mut self, range: &str) -> Vec<String> {
        self.out(&["diff", "--name-only", range])
            .lines()
            .filter(|l| !l.is_empty())
            .map(String::from)
            .collect()
    }

    fn free_cargo(&mut self, sha: &str, checks: &Checks) -> (Vec<String>, String) {
        let log = DevHome::of(&self.q.tools)
            .join("sessions")
            .join(format!("cargo-{}.log", short(sha)));
        let first = Cargo::slots_in(&Cargo::home())[0].clone();
        self.say(&format!("  {} waits for the cargo lock", short(sha)));
        let _slot = self.take_slot(
            &first,
            &format!("cargo checks of {}", short(sha)),
            "runs its cargo checks",
            Some(&log),
        );
        self.say(&format!("  {} runs cargo (fmt, clippy)", short(sha)));
        let bad = Cargo {
            root: &Cargo::rust_root(&self.work.join("ship")),
            log: &log,
            program: &Program::cargo(),
        }
        .free(checks);
        (bad, log.display().to_string())
    }

    fn push(&mut self, sha: &str) -> bool {
        self.quiet(&["push", "-q", "origin", &format!("{sha}:main")])
    }

    fn flight(&mut self, folder: &str) -> Option<Flight> {
        serde_json::from_str(&fs::read_to_string(self.flight_file(folder)).ok()?).ok()
    }

    fn set_flight(&mut self, folder: &str, record: Option<&Flight>) {
        let file = self.flight_file(folder);
        let _ = match record.and_then(|r| serde_json::to_string(r).ok()) {
            Some(line) => fs::write(file, format!("{line}\n")),
            None => fs::remove_file(file),
        };
    }

    fn queued_as(&mut self, folder: &str, title: &str) -> bool {
        self.q.exact(folder, title).len() == 1
    }

    fn not_last_part(&mut self, folder: &str, title: &str, ahead: u32) -> bool {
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

    fn queued_now(&mut self, folder: &str) -> Option<Vec<String>> {
        let _ = files::with_lock(&self.state("queue-folder.lock.d"), || {
            self.q.branch.git(&["fetch", "-q", "origin", BRANCH])
        });
        let listed = self.q.branch.git(&[
            "ls-tree",
            "--name-only",
            &format!("origin/{BRANCH}"),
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
            .filter(|name| name.ends_with(".item") || name.ends_with(".json"))
            .filter_map(|name| {
                let file = name.rsplit('/').next()?;
                Some(file.rsplit_once('.')?.0.to_string())
            });
        Some(stems.filter(|id| !pushed.contains(id)).collect())
    }

    fn unmet_needs(&mut self, folder: &str) -> Vec<String> {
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

    fn held_by_hand(&mut self, folder: &str) -> Vec<String> {
        let state = DevHome::of(&self.q.tools).join("state");
        let mut kept = Kept::default();
        let found: Vec<_> = items::folder(&mut kept, &self.q.pairs.root, folder)
            .rows
            .into_iter()
            .map(|(item, ..)| item)
            .collect();
        let paused = Holds::read(&state).paused;
        if paused.contains_key(ALL) || paused.contains_key(&id_of(folder)) {
            return found.into_iter().map(|item| item.id).collect();
        }
        let mark = LaneMark::pause_here(&state, folder);
        let mark = mark.trim();
        let lane = Lane::state_of(folder);
        let turn = Order::saved_turn(&mut kept, &state, folder, lane);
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

    fn freeze(&mut self, folder: &str) -> Option<Vec<String>> {
        let record: Value =
            serde_json::from_str(&fs::read_to_string(self.freeze_file(folder)).ok()?).ok()?;
        record.get("freeze")?.as_array().map(|ids| {
            ids.iter()
                .filter_map(|id| id.as_str().map(String::from))
                .collect()
        })
    }

    fn keep_freeze(&mut self, folder: &str, ids: &[String]) {
        let _ = files::update_record(&self.freeze_file(folder), |record| {
            record.insert("freeze".into(), ids.into());
        });
    }

    fn suite(&mut self, sha: &str) -> Suite {
        testsjob::world::Real::at(&self.q.tools).release_suite(sha)
    }

    fn queue_failures(&mut self, sha: &str, log: &str, failed: &[String]) -> Vec<String> {
        let tag = format!("main {}", short(sha));
        Failed::queue_bugs(
            &mut testsjob::world::Real::at(&self.q.tools),
            &tag,
            log,
            failed,
        );
        let tests: Vec<String> = failed.iter().map(|line| Failed::of(line).test).collect();
        self.q
            .pairs
            .in_dir("tests")
            .into_iter()
            .filter(|item| {
                let text = text_of(item, &self.q.pairs.md(item));
                tests.iter().any(|test| Failed::matches_text(test, &text))
            })
            .map(|item| item.id)
            .collect()
    }

    fn mark_high(&mut self, folder: &str, ids: &[String]) {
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

    fn parked_text(&mut self, folder: &str, id: &str) -> Option<(String, String)> {
        let item = self
            .q
            .pairs
            .in_dir(&format!("parked/{folder}"))
            .into_iter()
            .find(|item| item.id == id)?;
        Some((item.title.clone(), text_of(&item, &self.q.pairs.md(&item))))
    }

    fn write_topic(&mut self, name: &str, text: &str) -> bool {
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

    fn gate_wait(&mut self) -> Option<i64> {
        let held: Option<serde_json::Value> = fs::read_to_string(self.state("gate-held.json"))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok());
        Freeze::gate_wait_in(held.as_ref(), &Zoned::now())
    }

    fn tag_at(&mut self) -> i64 {
        let tag = self.newest_tag();
        if tag.is_empty() {
            0
        } else {
            self.git(&["log", "-1", "--format=%ct", &tag])
                .stdout
                .trim()
                .parse()
                .unwrap_or(0)
        }
    }

    fn seconds(&mut self) -> i64 {
        Timestamp::now().as_second()
    }

    fn docs_swept_at(&mut self) -> Option<i64> {
        let ago = files::age_of(&self.state(".docswept"))?;
        Some(self.seconds() - ago.cast_signed())
    }

    fn docs_wait_began(&mut self) -> Option<i64> {
        let ago = files::age_of(&self.state(".docswait"))?;
        Some(self.seconds() - ago.cast_signed())
    }

    fn docs_stopped(&mut self) -> Option<String> {
        let paused = Holds::read(&DevHome::of(&self.q.tools).join("state")).paused;
        if paused.contains_key(ALL) {
            return Some("the sessions are held".into());
        }
        paused
            .contains_key(pause_id("docsweep"))
            .then(|| "its Pause is on".into())
    }

    fn docs_sweep(&mut self, head: &str) -> Result<Vec<String>, Error> {
        let tmux = RealTmux;
        let began = self.seconds();
        let joined = tmux.has(sweep::DOCS_SWEEP);
        if !joined {
            tmux.start(
                sweep::DOCS_SWEEP,
                &format!("{} docsweep run {head}", Program::run_line(&self.q.tools)),
            );
        }
        for _ in 0..DOCS_POLLS {
            if !tmux.has(sweep::DOCS_SWEEP) {
                break;
            }
            self.sleep(DOCS_POLL_SECONDS);
        }
        if tmux.has(sweep::DOCS_SWEEP) {
            return Err(Error::Failed("it still runs after 2 hours".into()));
        }
        if !joined && self.docs_swept_at().is_none_or(|at| at < began) {
            return Err(Error::Failed("the session did not start".into()));
        }
        let record = files::object(&self.state("docsweep.json"));
        if let Some(why) = record
            .get("stopped")
            .and_then(Value::as_str)
            .filter(|why| !why.is_empty())
        {
            return Err(Error::Waits(why.into()));
        }
        if record.get("finished") != Some(&Value::Bool(true)) {
            return Err(Error::Failed("the session did not end READY".into()));
        }
        let ids = Docs::app_ids(&record, self.queued_now("app").unwrap_or_default())?;
        if !ids.is_empty() {
            let _ = fs::write(self.state(".docswait"), "");
        }
        Ok(ids)
    }

    fn queue_done(&mut self, folder: &str, title: &str, sha: &str) -> String {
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
        if let Some(part) = files.of(n) {
            let text = fs::read_to_string(&part).unwrap_or_default();
            if let Err(refused) = QueueBy::as_runner(|| {
                self.queuedir(&["replace", folder, name, &part.display().to_string()])
            }) {
                self.say(&format!("  {refused}"));
            }
            files.remove(n);
            if Parts::more(&text) {
                return String::new();
            }
        } else if Parts::not_last(&words) {
            self.say(&format!(
                "  '{title}' has parts left and its build wrote no part text: it stays queued"
            ));
            return String::new();
        }
        match self.queuedir(&["done", folder, name, &short(sha)]) {
            Ok(_) => String::new(),
            Err(refused) => {
                self.say(&format!("  {refused}"));
                "the queue folder did not take it (see queue.log)".to_string()
            }
        }
    }
}

impl ShipWorld for Real {
    fn is_commit(&mut self, sha: &str) -> bool {
        (4..=40).contains(&sha.len())
            && sha.bytes().all(|b| b.is_ascii_hexdigit())
            && self
                .git(&["cat-file", "-e", &format!("{sha}^{{commit}}")])
                .ok()
    }

    fn changed(&mut self, sha: &str) -> Vec<String> {
        self.out(&["diff", "--name-only", &format!("{MAIN}...{sha}")])
            .lines()
            .filter(|l| !l.is_empty())
            .map(String::from)
            .collect()
    }

    fn file_at(&mut self, sha: &str, path: &str) -> Option<String> {
        let shown = self.git(&["show", &format!("{sha}:{path}")]);
        shown.ok().then_some(shown.stdout)
    }

    fn parse(&mut self, path: &str, text: &str) -> Parsed {
        Parsed::of_file(path, text, Duration::from_secs(PARSE_SECONDS))
    }

    fn write(&mut self, path: &str, text: &str) {
        let _ = Path::new(path).parent().map(fs::create_dir_all);
        let _ = fs::write(path, text);
    }

    fn log_of(&mut self, kind: &str, sha: &str) -> String {
        DevHome::of(&self.q.tools)
            .join("sessions")
            .join(format!("{kind}-{}.log", short(sha)))
            .display()
            .to_string()
    }

    fn fix_tree(&mut self, sha: &str) -> bool {
        let fix = self.fix();
        if let Some((branch, _)) = self
            .q
            .branch
            .keep_work(&fix, "fix", "Left in the fix folder")
        {
            self.say(&format!(
                "kept what the fix folder had uncommitted: branch {branch}"
            ));
        }
        self.tree_at(&fix, sha) && self.q.branch.run(&fix, &["clean", "-fdq"], "").ok()
    }

    fn cargo(&mut self, sha: &str, log: &str, checks: &Checks) -> Vec<String> {
        let (fix, tools, build) = (self.fix(), self.q.tools.clone(), short(sha));
        let lock = Cargo::slots_in(&Cargo::home())[0].clone();
        let (sweeper, builds) = (Cargo::home(), BuildsDisk::here().mount().to_path_buf());
        if let Err(why) = TargetSweep::stamp(&sweeper, &builds, &tools, &fix) {
            self.say(&format!("  target-sweep: {why}"));
        }
        let mut flakes: Vec<String> = vec![];
        let mut around = |run: &mut Run| {
            self.say(&format!("  {build} waits for the cargo lock"));
            let what = format!("cargo of {build}");
            let _slot = self.take_slot(&lock, &what, &format!("runs {what}"), Some(Path::new(log)));
            self.say(&format!("  {build} runs cargo tests"));
            let bad = run();
            let ended = Leftovers::end(&fix, "cargo check", &tools);
            if !ended.is_empty() {
                self.say(&ended);
            }
            let _ = TestSweep::run(&tools, &[fix.display().to_string()]);
            bad
        };
        let (root, program) = (Cargo::rust_root(&fix), Program::cargo());
        let cargo = Cargo {
            root: &root,
            log: Path::new(log),
            program: &program,
        };
        let mut on_flakes = |tests: &[String]| flakes.extend_from_slice(tests);
        let bad = cargo.run(checks, &mut around, &mut on_flakes);
        if !flakes.is_empty() {
            self.flaky(sha, &flakes);
        }
        if let Err(why) = TargetSweep::used(&tools, &sweeper, &builds, &fix) {
            self.say(&format!("  target-sweep: {why}"));
        }
        bad
    }

    fn base_commits(&mut self, sha: &str) -> Vec<Commit> {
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

    fn names_item(&mut self, subject: &str) -> bool {
        self.q
            .items_in("queued", &self.lane.folder)
            .iter()
            .any(|item| same_title(&item.title, subject))
    }

    fn item_text(&mut self, title: &str) -> Option<String> {
        let names = self.q.exact(&self.lane.folder, title);
        let [name] = names.as_slice() else {
            return None;
        };
        self.words(&self.lane.folder, name)
    }

    fn item_done(&mut self, title: &str, sha: &str) -> bool {
        let shas = self.q.shipped_shas(&self.lane.folder, title);
        if shas.is_empty() {
            return false;
        }
        let cherry = self.out(&["cherry", MAIN, sha]);
        shas.iter().any(|done| sha.starts_with(done.as_str()))
            || (!cherry.is_empty() && !cherry.contains('+'))
    }

    fn parked_slug(&mut self, title: &str) -> Option<String> {
        self.q
            .find(&self.lane.folder, title, "parked", true)
            .map(|_| slug_of(title))
    }

    fn bugs_queued(&mut self) -> usize {
        if std::env::var("LIFTED").is_ok_and(|lifted| lifted == "1") {
            return 0;
        }
        let Some(left) = Freeze::left(self, "bugs") else {
            return 0;
        };
        let paths = self.out(&["ls-tree", "-r", "--name-only", &format!("origin/{BRANCH}")]);
        let mut look = |id: &str| self.not_done_item(&paths, id);
        let mut count = 0;
        for id in left {
            let needs = look(&id).map(|(_, needs)| needs).unwrap_or_default();
            count += usize::from(!Freeze::needs_app_item(&needs, &mut look));
        }
        count
    }

    fn joined(&mut self, title: &str) -> Option<String> {
        Joined::of(&DevHome::of(&self.q.tools).join("state"), title)
    }

    fn drop_joined(&mut self, title: &str) {
        Joined::drop(&DevHome::of(&self.q.tools).join("state"), title);
    }

    fn close_joins(&mut self, title: &str) -> Option<String> {
        Joined::close(&DevHome::of(&self.q.tools).join("state"), title)
    }

    fn open_joins(&mut self, title: &str) {
        Joined::open(&DevHome::of(&self.q.tools).join("state"), title);
    }

    fn fix_session(
        &mut self,
        prompt: &str,
        retry: bool,
        sha: &str,
        title: &str,
        seen: Option<&str>,
    ) -> SessionEnd {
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
        let look = |w: &mut Real| {
            if !over.exists() && Flight::item_ended(w, sha, title, seen).is_some() {
                let _ = fs::write(&over, "");
            }
        };
        look(self);
        let status = part.spawn().ok().and_then(|mut child| loop {
            match Process::ended_within(&mut child, LOOK) {
                Some(ended) => break ended,
                None => look(self),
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

#[cfg(test)]
#[path = "tests/world.rs"]
mod tests;
