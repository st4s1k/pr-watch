// The shipping's world, read and written for real (it was the park, release and push parts of runner/ts/shipworld.mjs, with
// macworld.mjs's `macWaits` and prw.ts's `readOf`; and the ship's own checks and fix session, the ship's entries of it and of
// parsefile.mjs): git in the clone, the ship lock state/.ship.lock, the queue folder, bin/release.sh in the work folder
// `release`, a replay over main in the work folder `ship` or onto a fixed item in a build folder (rebase.rs, its world clash.rs;
// a clash's short session runs in this process), the item in flight (state/shipping-<folder>.json), PR Watch's own word for the
// sessions that wait (`prw mac-waits --json`, never its files or code). The ship's checks: a commit's files from git, bash -n on
// a temp file, the fix folder, cargo there under the one cargo lock (~/.cargo/prw-test.lock, the tests job's too:
// testsjob/world.rs), the item in the runner's own queue folder, the Bugs queue's size on origin/queue. The fix session is a
// process of the built program (`prw-dev run session`, session/). A flaky test's item is the tests job's (testsjob/bugs.rs),
// queued in this process.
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
use crate::cmds::devhome::DevHome;
use crate::cmds::docsweep::sweep;
use crate::cmds::lanemark::LaneMark;
use crate::cmds::targetsweep::TargetSweep;
use crate::cmds::testsweep::TestSweep;
use crate::cmds::{files, queuedir};
use crate::control::holds::{Holds, ALL};
use crate::control::start::STOPPED;
use crate::control::stop::StopAll;
use crate::control::{RealTmux, Tmux};
use crate::devchat::NAME as DEV_CHAT;
use crate::loops::gate::GateAsk;
use crate::program::Program;
use crate::queue::pairs::Pairs;
use crate::queue::partfiles::PartFiles;
use crate::queue::ran::Ran;
use crate::queue::text::{slug_of, text_of};
use crate::queue::vip::Vip;
use crate::queue::{Queue, BRANCH};
use crate::reader::holds::pause_id;
use crate::reader::items::same_title;
use crate::reader::parts::Parts;
use crate::reader::testsjob::newest_release;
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
pub(crate) const KIND: &str = ".release-kind"; // the bump the pushes since the newest tag asked for
const ASK_LIMIT: Duration = Duration::from_secs(10); // what the mac-waits command has to answer
const LOOK: Duration = Duration::from_secs(30); // between two looks at the item while a fix session runs
const ROOM_LOOK: u64 = 60;
const DOCS_POLL_SECONDS: u64 = 30; // between two looks at the docs sweep's tmux session
const DOCS_POLLS: u32 = 240; // so 2 hours at most

/// The real world of one tools folder: its queue (and the git it runs in the clone), the runner that ships and the work folders
/// (a release is cut in `release` there). `loud`: each queue.log line is printed too; `said`: the lines said so far;
/// `answer`: the file a ship's fix session writes its answer file's path to ("": none)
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
    /// The world of this queue and runner, each line printed
    pub fn on(q: Queue, lane: Lane) -> Real {
        // the work folders: PR_WATCH_WORK, else pr-watch-work beside the clone; setup's link to pr-watch-work.noindex: the real folder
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

    /// The process that runs a mockup session in the clone to draw a missing picture again
    pub(crate) fn mockup_part(&self, id: &str, brief: &str) -> Command {
        let end =
            crate::queue::pictures::Waits::end_file(&DevHome::of(&self.q.tools).join("state"), id);
        let repo = self.q.branch.repo.display().to_string();
        let end_path = end.display().to_string();
        self.own_part(&["session", "mockup", &repo, &end_path, brief])
    }

    /// Starts a mockup session in the clone to draw a missing picture again, without waiting for it to finish
    pub fn draw_again(&self, id: &str, brief: &str) -> bool {
        let _ = fs::remove_file(crate::queue::pictures::Waits::end_file(
            &DevHome::of(&self.q.tools).join("state"),
            id,
        )); // an old end is no answer to this one
        let mut part = self.mockup_part(id, brief);
        part.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .is_ok()
    }

    /// The world of this tools folder: the runner is LANE's (BUILDER its second builder, WHO another name in a lock); `folder`:
    /// the queue folder a park looks in, "" for the lane's own
    pub fn at(tools: &Path, folder: &str) -> Real {
        let env = |name: &str| std::env::var(name).unwrap_or_default();
        Real::on(
            Queue::at(tools),
            Lane::of(&env("LANE"), &env("BUILDER"), &env("WHO"), folder),
        )
    }

    /// `text` with the folders of this clone in it: a session's task, a ship's fix prompt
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

    /// A message to the dev chat (session/tell.rs), the run in the tools' state folder: why it was not sent, none when it was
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

    /// git in the clone
    pub(crate) fn git(&self, args: &[&str]) -> Ran {
        self.q.branch.run(&self.q.branch.repo, args, "")
    }

    /// What that git printed, trimmed
    pub(super) fn out(&self, args: &[&str]) -> String {
        self.git(args).stdout.trim().to_string()
    }

    /// That git in the clone, said as `Branch::quiet` says it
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

    /// A queued item's whole text, as node reads it; none when its pair cannot be read
    pub(crate) fn words(&self, folder: &str, name: &str) -> Option<String> {
        let item = self
            .q
            .pairs
            .read(&Pairs::rel_of("queued", folder, name))
            .ok()?;
        Some(text_of(&item, &self.q.pairs.md(&item)))
    }

    /// One part of this program (`prw-dev run <words>`), a process of its own in this tools folder. A session it starts is no
    /// runner: the `QUEUE_BY` this command set for its own queue moves does not reach it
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

    /// That queue's lane file, where the list of items a release waits for is kept
    fn freeze_file(&self, folder: &str) -> PathBuf {
        let state = DevHome::of(&self.q.tools).join("state");
        state.join(LaneMark::file_name(&state, folder))
    }

    fn flight_file(&self, folder: &str) -> PathBuf {
        self.state(&format!("shipping-{folder}.json"))
    }

    /// The work folder `ship` there and clean: made at its first use, a rebase left there given up, its changes dropped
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

    /// `sha`'s commits after `from` ("": those not on `onto`) replayed onto `onto` in `dir`, checked out there (rebase.rs's
    /// `replay`): git's rebase with the merge drivers, the docs pictures settled; any other clash gets one short session in the
    /// fix folder, which `session` runs (its task and label). The new sha, "" when it could not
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

    /// What a clash's session is told of its caller. `held`: this process holds the ship lock, so the session does not wait for
    /// it and no runner's own Pause holds it
    fn clash_flags(&self, held: bool) -> Flags {
        Flags {
            held: held.then(|| self.state(LOCK).display().to_string()),
            ..Flags::default()
        }
    }

    /// The same with a real session in the clone, in this process. `held`: this process holds the ship lock. No time limit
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
        let mut waits = false;
        let mut session = |task: &str, label: &str| {
            let end = QueueBy::as_no_runner(|| {
                SessionCmd::start_as(&tools, &repo, task, label, Opts::default(), flags.clone())
            });
            waits |= end.waits();
            end
        };
        match self.replay_with(dir, sha, onto, from, &mut session) {
            _ if waits => Replayed::WaitsForSource,
            moved if moved.is_empty() => Replayed::Failed,
            moved => Replayed::On(moved),
        }
    }

    /// A queue.log line with the lane's tag, printed too when `loud`
    pub(crate) fn line_out(tools: &Path, tag: &str, line: &str, loud: bool) {
        files::say(tools, &format!("{tag}{line}"));
        if loud {
            println!("{} {tag}{line}", Queue::now());
        }
    }

    /// One queuedir verb on that queue: why it was refused or not pushed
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

    /// `dir` a clean worktree of the clone at `sha`; what was left changed there dropped (the runner's own folder)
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

    /// The tests that failed in the full run and passed alone ("binary name" pairs): flaky.log and an item for each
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

    /// The lane and needs of the item `id` that is not done, from the queue branch's file list `paths`; none for a done or unknown one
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
        self.take_lock(&self.state(LOCK), what, next, None); // its holder: this process, so one that died lets go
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
        }; // a red suite waits on it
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
            self.say(&format!("  the last shipped sha was not kept: {why}")); // the next item would move onto an older main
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

    /// release.sh's tests: only that its head is `sha` (RELEASE_TESTS); the tests job tests each release. No time limit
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
            ); // its step now
        }
        let rel = self.work.join("release");
        let folder = rel.display().to_string();
        if !rel.is_dir() {
            self.git(&["worktree", "add", "-q", "--detach", &folder, sha]); // made at its first use (a new Mac's)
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
            &Prw::path(),
            &["mac-waits", "--json"],
            ASK_LIMIT,
        )?)
    }

    fn is_ancestor(&mut self, a: &str, b: &str) -> bool {
        self.git(&["merge-base", "--is-ancestor", a, b]).ok()
    }

    /// Over main in the work folder `ship`, under the ship lock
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

    /// In the work folder `ship`, never the test folder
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

    /// The item files in that folder on origin/queue, fetched fresh, less those of a push that is on main and not yet marked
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

    fn queue_failures(&mut self, sha: &str, log: &str, failed: &[String]) {
        let tag = format!("main {}", short(sha));
        Failed::queue_bugs(
            &mut testsjob::world::Real::at(&self.q.tools),
            &tag,
            log,
            failed,
        );
    }

    fn mark_vip(&mut self, folder: &str, ids: &[String], who: &str) {
        for id in ids {
            let _ = Vip(&self.q).on(&[folder.into(), id.clone()], who, &Queue::iso_now());
            // not marked: the item builds in its turn
        }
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
        Some(self.seconds() - ago as i64)
    }

    fn docs_wait_began(&mut self) -> Option<i64> {
        let ago = files::age_of(&self.state(".docswait"))?;
        Some(self.seconds() - ago as i64)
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

    /// The sweep runs in its own tmux session (the board and Run now see it), the cut waits for it to end: the ids of the app docs
    /// items it queued, when the record queued an app page. A sweep already running (a Run now) is waited for, not started twice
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
        if record.get("finished") != Some(&Value::Bool(true)) {
            return Err(Error::Failed("the session did not end READY".into()));
        }
        let ids = Docs::app_ids(&record, self.queued_now("app").unwrap_or_default())?;
        if !ids.is_empty() {
            let _ = fs::write(self.state(".docswait"), ""); // the 3 hours count from now
        }
        Ok(ids)
    }

    /// The shipped item leaves the queue with its commit, or takes its part text and stays (it leaves too when that text says
    /// every part is built); no part text and two or more
    /// parts left: it stays as it is
    fn queue_done(&mut self, folder: &str, title: &str, sha: &str) -> String {
        let names = self.q.exact(folder, title);
        let [name] = names.as_slice() else {
            let why = if names.is_empty() {
                "no queued item has that title".to_string()
            } else {
                format!("{} queued items have that title", names.len())
            };
            self.say(&format!("  could not mark {title} done: {why}")); // a try again cannot help: said, settled
            return String::new();
        };
        let words = self.words(folder, name).unwrap_or_default();
        let (files, n) = (
            PartFiles::new(&self.q.tools, folder, title),
            Parts::hand(&words),
        );
        if let Some(part) = files.of(n) {
            let text = fs::read_to_string(&part).unwrap_or_default();
            if let Err(refused) =
                self.queuedir(&["replace", folder, name, &part.display().to_string()])
            {
                self.say(&format!("  {refused}"));
            }
            files.remove(n);
            if Parts::more(&text) {
                return String::new();
            } // the new text says every part is built: the item is done with this commit
        } else if Parts::not_last(&words) {
            self.say(&format!(
                "  '{title}' has parts left and its build wrote no part text: it stays queued"
            )); // not the last part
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

    /// A replay's clash is settled here too (clash.rs)
    fn fix_tree(&mut self, sha: &str) -> bool {
        let fix = self.fix();
        // a doctor may be working here (2026-10-29): what is uncommitted goes on a stopped/ branch, not wiped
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
        // no file a session left
    }

    /// fmt, clippy and the tests run under a cargo slot. After them its test binaries and what they started are ended,
    /// what the killed ones left in the temp folder goes, and the build files this run did not use
    fn cargo(&mut self, sha: &str, log: &str, checks: &Checks) -> Vec<String> {
        let (fix, tools, build) = (self.fix(), self.q.tools.clone(), short(sha));
        let lock = Cargo::slots_in(&Cargo::home())[0].clone();
        if let Err(why) = TargetSweep::stamp(&fix) {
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
        if let Err(why) = TargetSweep::used(&tools, &fix) {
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

    /// The bugs queued at the last release that are still queued (freeze.rs); 0 for a VIP item's ship (VIP=1) and when the look
    /// failed (offline, no queue folder here). Only the feature runner's ship asks (shipping.rs)
    fn bugs_queued(&mut self) -> usize {
        if std::env::var("VIP").is_ok_and(|vip| vip == "1") {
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
            count += usize::from(!Freeze::needs_app_item(&needs, &mut look)); // a bug that waits for an app item does not hold the runner
        }
        count
    }

    /// The session runs in the built program (`prw-dev run session fix <clone> <end file> <prompt> ...`, session/cmd.rs), a process
    /// of its own beside this ship; what it says shows on the pane as it comes. The item is looked at before it starts and every
    /// 30 s after: once it ended, the over file ends the session's wait to start. A session's process that failed ends this ship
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
        part.env("PRW_SESSION_LOOP", std::process::id().to_string()); // it ends itself once this ship is gone
        let look = |w: &mut Real| {
            if !over.exists() && Flight::item_ended(w, sha, title, seen).is_some() {
                let _ = fs::write(&over, "");
            }
        };
        look(self); // before the start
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
