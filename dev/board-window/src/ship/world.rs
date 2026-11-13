// The shipping's world, read and written for real (it was the park, release and push parts of runner/ts/shipworld.mjs, with
// macworld.mjs's `macWaits` and prw.ts's `readOf`; the ship's own checks and its fix session are shipworld.rs): git in the
// clone, the ship lock state/.ship.lock, the queue folder, bin/release.sh in the work folder `release`, a replay over main in
// the work folder `ship` or onto a fixed item in a build folder (rebase.rs, its world rebaseworld.rs; a clash's short session
// runs in this process), the item in flight (state/shipping-<folder>.json), PR Watch's own word for the sessions that wait
// (`prw mac-waits --json`, never its files or code).
use super::hold::{hold, note_of, LockWorld, Step};
use super::macwait::{waits_of, MacWait};
use super::mark::Flight;
use super::rebase;
use super::rebaseworld::Clash;
use super::freeze;
use super::release::{keep_failed, ships};
use super::suite::Suite;
use super::{short, Lane, World, MAIN};
use crate::bundle::{part, run_line};
use crate::cmds::{files, lanemark, queuedir};
use crate::queue::git::Ran;
use crate::queue::pair::{md_of, pairs_in, read_item, rel_of};
use crate::queue::text::{slug_of, text_of};
use crate::queue::{now, Queue, BRANCH};
use crate::reader::testsjob::newest_release;
use crate::session::cmd::start_as;
use crate::testsjob::{self, bugs::queue_bugs};
use crate::Error;
use crate::session::world::Flags;
use crate::session::{End, Opts};
use jiff::{Timestamp, Zoned};
use regex::Regex;
use serde_json::Value;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{mpsc, LazyLock};
use std::time::Duration;

pub(crate) const LOCK: &str = ".ship.lock";
const KIND: &str = ".release-kind"; // the bump the pushes since the newest tag asked for
const ASK_LIMIT: Duration = Duration::from_secs(10); // what the mac-waits command has to answer
const VERSION: i64 = 1; // the JSON version the dev tools read
const SSH_NOISE: [&str; 3] = ["post-quantum", "store now", "upgraded"]; // the SSH warnings git passes on

/// What the runner takes from its environment and a command it runs must not get (twin of `TAKEN` in runner/ts/world.mjs)
const TAKEN: [&str; 18] = [
    "LANE", "BUILDER", "HELD", "WHO", "FIRST", "T", "S", "LOG", "TAG", "DEV", "REPO", "TEST", "W", "FIX", "SHIPPED", "PR_WATCH_REPO", "PR_WATCH_WORK", "PR_WATCH_TOOLS",
];

/// The real world of one tools folder: its queue (and the git it runs in the clone), the runner that ships and the work folders
/// (a release is cut in `release` there). `loud`: each queue.log line is printed too; `said`: the lines said so far;
/// `answer`: the file a ship's fix session writes its answer file's path to ("": none)
pub struct Real {
    pub q: Queue,
    pub lane: Lane,
    pub work: PathBuf,
    pub loud: bool,
    pub said: Vec<String>,
    pub answer: String,
}

/// A command's environment: the runner's own, without what the runner takes from it, and no incremental files, as CI builds do
/// (twin of `ownEnv` in runner/ts/world.mjs)
pub(crate) fn own_env(command: &mut Command) {
    for name in TAKEN {
        command.env_remove(name);
    }
    command.env("CARGO_INCREMENTAL", "0");
}

/// Who moves an item in the queue's own line, for a ship and a doctor's push
pub(crate) const BY_RUNNER: &str = "the runner";

/// This command's queue moves are said as the runner's (QUEUE_BY is `BY_RUNNER`)
pub(super) fn runner_named() -> bool {
    std::env::var("QUEUE_BY").is_ok_and(|by| by == BY_RUNNER)
}

/// The queue's line says the runner moved the item (as node's push did), so a part's new words go in while its item still reads
/// as building. Set for this command's own queue moves, unless its caller named another
pub(super) fn by_runner() {
    if std::env::var_os("QUEUE_BY").is_none_or(|by| by.is_empty()) {
        std::env::set_var("QUEUE_BY", BY_RUNNER);
    }
}

/// `f` run as the runner: the queue's own line says the runner moved the item. QUEUE_BY is set for this call alone, unless its
/// caller named another: a session started later must not get it
pub(crate) fn as_runner<T>(f: impl FnOnce() -> T) -> T {
    let ours = std::env::var_os("QUEUE_BY").is_none_or(|by| by.is_empty());
    if ours {
        std::env::set_var("QUEUE_BY", BY_RUNNER);
    }
    let went = f();
    if ours {
        std::env::remove_var("QUEUE_BY");
    }
    went
}

/// `f` run as no runner: a session started in this process is none, so the QUEUE_BY this command set for its own queue moves
/// does not reach it
fn as_no_runner<T>(f: impl FnOnce() -> T) -> T {
    let ours = runner_named();
    if ours {
        std::env::remove_var("QUEUE_BY");
    }
    let went = f();
    if ours {
        std::env::set_var("QUEUE_BY", BY_RUNNER);
    }
    went
}

/// This command cannot go on (a file it must write, a part of node that failed): said on its pane, exit 1 with no answer, so the
/// loop starts the ship again, as it did when node's own ship failed
pub(super) fn give_up(why: &str) -> ! {
    eprintln!("{why}");
    std::process::exit(1)
}

/// A queue.log line with the lane's tag, printed too when `loud`
pub(crate) fn line_out(tools: &Path, tag: &str, line: &str, loud: bool) {
    files::say(tools, &format!("{tag}{line}"));
    if loud {
        println!("{} {tag}{line}", now());
    }
}

/// What `asked` ("prw mac-waits --json") gave: its JSON, or why it gave none. `status`: none when a signal ended it
fn read_of(asked: &str, status: Option<i32>, stdout: &str, stderr: &str) -> Result<Value, Error> {
    if status != Some(0) {
        let why = stderr.lines().map(str::trim).find(|l| !l.is_empty()).map(|l| format!(": {l}")).unwrap_or_default();
        return Err(Error::Failed(format!("{asked} failed (exit {}){why}", status.map_or("null".to_string(), |s| s.to_string()))));
    }
    let json: Value = serde_json::from_str(stdout).map_err(|_| Error::Unread(format!("{asked} printed no JSON")))?;
    if json["version"].as_i64() != Some(VERSION) {
        let version = json.get("version").map_or("undefined".to_string(), Value::to_string);
        return Err(Error::Failed(format!("{asked} is version {version}, the dev tools read {VERSION}")));
    }
    Ok(json)
}

/// What that command printed, with nothing to read, when it ended within `limit`: none when it did not (it is killed); an
/// error when it did not start
pub(crate) fn output_within(command: &mut Command, limit: Duration) -> std::io::Result<Option<std::process::Output>> {
    let child = command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
    let pid = child.id();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || drop(tx.send(child.wait_with_output())));
    match rx.recv_timeout(limit) {
        Ok(out) => out.map(Some),
        Err(_) => {
            // SAFETY: SIGKILL to the child this function started and still waits for
            unsafe { libc::kill(pid as i32, libc::SIGKILL) };
            Ok(None)
        }
    }
}

/// That git in `dir`, what it says printed (when `loud`) without the SSH warnings (twin of `quietGit`): whether it went well
pub(crate) fn quiet_git(q: &Queue, dir: &Path, args: &[&str], loud: bool) -> bool {
    let ran = q.run(dir, args, "");
    if loud {
        let said = format!("{}{}", ran.stdout, ran.stderr);
        said.lines().filter(|l| !l.is_empty() && !SSH_NOISE.iter().any(|noise| l.contains(noise))).for_each(|l| println!("{l}"));
    }
    ran.ok()
}

/// PR Watch's public command: ~/.local/bin/prw when it is there (the runner's tmux may lack that folder on its PATH)
pub(crate) fn prw_path() -> PathBuf {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/bin/prw");
    if home.exists() { home } else { PathBuf::from("prw") }
}

/// `prw <words>` read as JSON, with `limit` to answer: its JSON, or why it gave none (twin of `prwJson` and prw.ts's `readOf`)
pub(crate) fn ask_prw(prw: &Path, words: &[&str], limit: Duration) -> Result<Value, Error> {
    let asked = format!("prw {}", words.join(" "));
    let did_not = |why: &dyn std::fmt::Display| Error::Failed(format!("{asked} did not run ({why})"));
    match output_within(Command::new(prw).args(words), limit) {
        Ok(Some(out)) => read_of(&asked, out.status.code(), &String::from_utf8_lossy(&out.stdout), &String::from_utf8_lossy(&out.stderr)),
        Ok(None) => Err(did_not(&format!("no answer in {} s", limit.as_secs()))),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Err(Error::Failed("prw is not found".to_string())),
        Err(e) => Err(did_not(&e)),
    }
}

impl Real {
    /// The world of this queue and runner, each line printed
    pub fn on(q: Queue, lane: Lane) -> Real {
        // the work folders: PR_WATCH_WORK, else pr-watch-work beside the clone; setup's link to pr-watch-work.noindex: the real folder
        let named = std::env::var_os("PR_WATCH_WORK").filter(|v| !v.is_empty()).map(PathBuf::from);
        let work = named.unwrap_or_else(|| q.repo.parent().unwrap_or(&q.repo).join("pr-watch-work"));
        let work = fs::canonicalize(&work).unwrap_or(work);
        Real { q, lane, work, loud: true, said: vec![], answer: String::new() }
    }

    /// The world of this tools folder: the runner is LANE's (BUILDER its second builder, WHO another name in a lock); `folder`:
    /// the queue folder a park looks in, "" for the lane's own
    pub fn at(tools: &Path, folder: &str) -> Real {
        let env = |name: &str| std::env::var(name).unwrap_or_default();
        Real::on(Queue::at(tools), Lane::of(&env("LANE"), &env("BUILDER"), &env("WHO"), folder))
    }

    pub(crate) fn state(&self, name: &str) -> PathBuf {
        self.q.tools.join("state").join(name)
    }

    /// git in the clone
    pub(crate) fn git(&self, args: &[&str]) -> Ran {
        self.q.run(&self.q.repo, args, "")
    }

    /// What that git printed, trimmed
    pub(super) fn out(&self, args: &[&str]) -> String {
        self.git(args).stdout.trim().to_string()
    }

    /// That git in the clone, said as `quiet_git` says it
    pub(super) fn quiet(&self, args: &[&str]) -> bool {
        quiet_git(&self.q, &self.q.repo, args, self.loud)
    }

    /// Returns once the lock folder `lock` is held by this process (one that died lets go) for that step; a wait is said in
    /// queue.log and, with `log`, in that log too
    pub(crate) fn take_lock(&self, lock: &Path, what: &str, next: &str, log: Option<&Path>) {
        let _ = lock.parent().map(fs::create_dir_all);
        let stopped = self.state(crate::control::start::STOPPED);
        let (tools, tag, loud) = (&self.q.tools, &self.lane.tag, self.loud);
        let w = LockWorld {
            stopped: &|| fs::read_to_string(&stopped).unwrap_or_default(),
            alive: &|pid| pid.parse::<i32>().is_ok_and(|p| p > 0 && files::alive(p)),
            sleep: &|seconds| std::thread::sleep(Duration::from_secs(seconds)),
            say: &|line| {
                line_out(tools, tag, line, loud);
                let file = log.and_then(|log| fs::OpenOptions::new().create(true).append(true).open(log).ok());
                let _ = file.map(|mut file| writeln!(file, "{}", line.trim()));
            },
        };
        hold(lock, &std::process::id().to_string(), &Step { who: &self.lane.who, what, next }, &w);
    }

    /// A queued item's whole text, as node reads it; none when its pair cannot be read
    pub(crate) fn words(&self, folder: &str, name: &str) -> Option<String> {
        let item = read_item(&self.q.root, &rel_of("queued", folder, name)).ok()?;
        Some(text_of(&item, &md_of(&self.q.root, &item)))
    }

    /// One part of this program (`prw-dev run <words>`), a process of its own in this tools folder. A session it starts is no
    /// runner: the `QUEUE_BY` this command set for its own queue moves does not reach it
    pub(crate) fn own_part(&self, words: &[&str]) -> Command {
        let mut part = part(&self.q.tools);
        part.args(words);
        if runner_named() {
            part.env_remove("QUEUE_BY");
        }
        part
    }

    fn release_log(&self, version: &str) -> PathBuf {
        self.q.tools.join("sessions").join(format!("release-{version}.log"))
    }

    /// That queue's lane file, where the list of items a release waits for is kept
    fn freeze_file(&self, folder: &str) -> PathBuf {
        let state = self.q.tools.join("state");
        state.join(lanemark::file_name(&state, folder))
    }

    fn flight_file(&self, folder: &str) -> PathBuf {
        self.state(&format!("shipping-{folder}.json"))
    }

    /// The work folder `ship` there and clean: made at its first use, a rebase left there given up, its changes dropped
    fn ship_tree(&self) -> PathBuf {
        let ship = self.work.join("ship");
        if !ship.is_dir() {
            self.git(&["worktree", "add", "-q", "--detach", &ship.display().to_string(), MAIN]);
        }
        self.q.run(&ship, &["rebase", "--abort"], "");
        self.q.run(&ship, &["reset", "-q", "--hard"], "");
        ship
    }

    /// `sha`'s commits after `from` ("": those not on `onto`) replayed onto `onto` in `dir`, checked out there (rebase.rs's
    /// `replay`): git's rebase with the merge drivers, the docs pictures settled; any other clash gets one short session in the
    /// fix folder, which `session` runs (its task and label). The new sha, "" when it could not
    pub fn replay_with(&mut self, dir: &Path, sha: &str, onto: &str, from: &str, session: &mut dyn FnMut(&str, &str) -> End) -> String {
        rebase::replay(&mut Clash { w: self, session }, dir, sha, onto, from)
    }

    /// What a clash's session is told of its caller. `held`: this process holds the ship lock, so the session does not wait for
    /// it and no runner's own Pause holds it
    fn clash_flags(&self, held: bool) -> Flags {
        Flags { held: held.then(|| self.state(LOCK).display().to_string()), ..Flags::default() }
    }

    /// The same with a real session in the clone, in this process. `held`: this process holds the ship lock. No time limit
    pub(crate) fn replay_in(&mut self, dir: &Path, sha: &str, onto: &str, from: &str, held: bool) -> String {
        let (tools, repo, flags) = (self.q.tools.clone(), self.q.repo.clone(), self.clash_flags(held));
        let mut session = |task: &str, label: &str| as_no_runner(|| start_as(&tools, &repo, task, label, Opts::default(), flags.clone()));
        self.replay_with(dir, sha, onto, from, &mut session)
    }
}

/// The merge drivers a replay picks with: CHANGELOG.md and the test ratchet merge by themselves, docs pictures keep main's
/// (runner/changelog.attributes; the drivers are the program's own parts, cmds/mergedrivers.rs)
pub fn drivers(tools: &Path) -> Vec<String> {
    let (t, run) = (tools.display(), run_line(tools));
    let pairs = [
        format!("core.attributesFile={t}/runner/changelog.attributes"),
        format!("merge.changelog.driver={run} changelog-merge %O %A %B"),
        "merge.keepmain.driver=true".to_string(),
        format!("merge.ratchet.driver={run} ratchet-merge %O %A %B"),
    ];
    pairs.into_iter().flat_map(|pair| ["-c".to_string(), pair]).collect()
}

/// The parts still to build, by the item's text: its "Built in N parts" line, less the lines with "Part K" and "built" (also
/// "Part 5, fifth slice built"). No "Built in" line: none. One in quote marks is talk about parts, not the item's own line: the
/// item about this rule quoted one and never left the queue, 2026-11-12
fn parts_left(text: &str) -> usize {
    static TOTAL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(?m)(?:^|[^"“])Built in ([0-9]+) parts"#).expect("a fixed pattern"));
    static BUILT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^.*\bPart [0-9]+\b.*\bbuilt\b").expect("a fixed pattern"));
    let total = TOTAL.captures(text).and_then(|found| found[1].parse::<usize>().ok()).unwrap_or(0);
    total.saturating_sub(BUILT.find_iter(text).count())
}

/// More parts to build, by the item's text
pub fn more_parts(text: &str) -> bool {
    parts_left(text) > 0
}

/// A build that shipped with no part text was not the last part: two or more parts are left by the item's text. With one left
/// it was the last part (the prompt tells the last part to write no file), and the item is done
pub fn not_last_part(text: &str) -> bool {
    parts_left(text) > 1
}

/// One queuedir verb on that queue: why it was refused or not pushed
fn queuedir_on(q: &Queue, words: &[&str]) -> Result<String, Error> {
    queuedir::run_on(q, &words.iter().map(|word| word.to_string()).collect::<Vec<_>>())
}

impl World for Real {
    fn hold(&mut self, what: &str, next: &str) {
        self.take_lock(&self.state(LOCK), what, next, None); // its holder: this process, so one that died lets go
    }

    fn let_go(&mut self) {
        let _ = fs::remove_dir_all(self.state(LOCK));
    }

    fn fetch(&mut self) {
        self.quiet(&["fetch", "-q", "origin"]);
    }

    fn main_head(&mut self) -> String {
        self.out(&["rev-parse", MAIN])
    }

    fn say(&mut self, line: &str) {
        line_out(&self.q.tools, &self.lane.tag, line, self.loud);
        self.said.push(line.to_string());
    }

    fn sleep(&mut self, seconds: u64) {
        std::thread::sleep(Duration::from_secs(seconds));
    }

    fn subject(&mut self, sha: &str) -> String {
        self.out(&["log", "-1", "--format=%s", sha])
    }

    fn queue_parked(&mut self, names: &[String], why: &str, build: &str) -> Option<(String, String)> {
        let folder = self.lane.folder.clone();
        let name = names.iter().find_map(|n| self.q.find(&folder, n, "queued", false))?;
        let title = self.q.title_in(&folder, &name, "queued");
        let slug = slug_of(&title);
        let note = if build == "-" { why.to_string() } else { format!("{why}; its build is refs/parked/{slug} ({build})") };
        let note = if folder == "tests" { format!("{note}; the maintainer decides") } else { note }; // a red suite waits on it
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
        if let Err(why) = lanemark::run(&self.q.tools, &[self.lane.marks.clone(), "shipped".to_string(), sha.to_string()]) {
            self.say(&format!("  the last shipped sha was not kept: {why}")); // the next item would move onto an older main
        }
    }

    fn newest_tag(&mut self) -> String {
        newest_release(&self.q.repo)
    }

    fn changelog_at(&mut self, sha: &str) -> String {
        self.git(&["show", &format!("{sha}:CHANGELOG.md")]).stdout
    }

    fn shipped_since(&mut self, sha: &str) -> Vec<String> {
        let tag = self.newest_tag();
        let files = if tag.is_empty() { self.out(&["ls-tree", "-r", "--name-only", sha]) } else { self.out(&["diff", "--name-only", &tag, sha]) };
        files.lines().filter(|path| ships(path)).map(String::from).collect()
    }

    fn kind_left(&mut self) -> String {
        fs::read_to_string(self.state(KIND)).unwrap_or_default().trim().to_string()
    }

    fn keep_kind(&mut self, kind: &str) {
        let _ = if kind.is_empty() { fs::remove_file(self.state(KIND)) } else { fs::write(self.state(KIND), format!("{kind}\n")) };
    }

    /// release.sh's tests: only that its head is `sha` (RELEASE_TESTS); the tests job tests each release. No time limit
    fn cut(&mut self, version: &str, sha: &str) -> bool {
        let lock = self.state(LOCK);
        if fs::read_to_string(lock.join("pid")).is_ok_and(|pid| pid.trim() == std::process::id().to_string()) {
            let _ = fs::write(lock.join("for"), format!("{}\n", note_of(&self.lane.who, &format!("release {version}")))); // its step now
        }
        let rel = self.work.join("release");
        let folder = rel.display().to_string();
        if !rel.is_dir() {
            self.git(&["worktree", "add", "-q", "--detach", &folder, sha]); // made at its first use (a new Mac's)
        }
        if self.q.run(&rel, &["checkout", "-q", "-B", "release-cut", sha], "").ok() {
            self.q.run(&rel, &["branch", "-q", "--set-upstream-to=origin/main"], "");
        }
        let log = self.release_log(version);
        let _ = fs::create_dir_all(self.q.tools.join("sessions"));
        let Ok(file) = fs::File::create(&log) else { return false };
        let Ok(errors) = file.try_clone() else { return false };
        let mut script = Command::new(rel.join("bin/release.sh"));
        script.arg(version).current_dir(&rel).stdin(Stdio::null()).stdout(file).stderr(errors);
        own_env(&mut script);
        script.env("RELEASE_TESTS", format!("test \"$(git rev-parse HEAD)\" = {sha}"));
        script.status().is_ok_and(|s| s.success())
    }

    fn keep_failed(&mut self, version: &str) -> String {
        keep_failed(&self.release_log(version), jiff::Timestamp::now()).display().to_string()
    }

    fn mac_waits(&mut self) -> Result<Vec<MacWait>, Error> {
        waits_of(&ask_prw(&prw_path(), &["mac-waits", "--json"], ASK_LIMIT)?)
    }

    fn is_ancestor(&mut self, a: &str, b: &str) -> bool {
        self.git(&["merge-base", "--is-ancestor", a, b]).ok()
    }

    /// Over main in the work folder `ship`, under the ship lock
    fn replay(&mut self, sha: &str) -> String {
        let ship = self.ship_tree();
        self.replay_in(&ship, sha, MAIN, "", true)
    }

    fn changed_in(&mut self, range: &str) -> Vec<String> {
        self.out(&["diff", "--name-only", range]).lines().filter(|l| !l.is_empty()).map(String::from).collect()
    }

    /// In the work folder `ship`, never the test folder
    fn free_cargo(&mut self, sha: &str) -> (Vec<String>, String) {
        let log = self.q.tools.join("sessions").join(format!("cargo-{}.log", short(sha)));
        let bad = super::cargo::run_free(&super::cargo::rust_root(&self.work.join("ship")), &log, &super::cargo::home().join("bin/cargo"));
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

    /// The item files in that folder on origin/queue, fetched fresh, less those of a push that is on main and not yet marked
    fn queued_now(&mut self, folder: &str) -> Option<Vec<String>> {
        let _ = files::with_lock(&self.state("queue-folder.lock.d"), || self.q.git(&["fetch", "-q", "origin", BRANCH]));
        let listed = self.q.git(&["ls-tree", "--name-only", &format!("origin/{BRANCH}"), &format!("{folder}/")]);
        if !listed.ok() {
            return None;
        }
        let pushed: Vec<String> = self.flight(folder).filter(|f| f.pushed).map_or(vec![], |f| f.titles.iter().flat_map(|t| self.q.exact(folder, t)).collect());
        let stems = listed.stdout.lines().filter(|name| name.ends_with(".item") || name.ends_with(".json")).filter_map(|name| {
            let file = name.rsplit('/').next()?;
            Some(file.rsplit_once('.')?.0.to_string())
        });
        Some(stems.filter(|id| !pushed.contains(id)).collect())
    }

    fn freeze(&mut self, folder: &str) -> Option<Vec<String>> {
        let record: Value = serde_json::from_str(&fs::read_to_string(self.freeze_file(folder)).ok()?).ok()?;
        record.get("freeze")?.as_array().map(|ids| ids.iter().filter_map(|id| id.as_str().map(String::from)).collect())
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
        queue_bugs(&mut testsjob::world::Real::at(&self.q.tools), &tag, log, failed);
    }

    fn parked_text(&mut self, folder: &str, id: &str) -> Option<(String, String)> {
        let item = pairs_in(&self.q.root, &format!("parked/{folder}")).into_iter().find(|item| item.id == id)?;
        Some((item.title.clone(), text_of(&item, &md_of(&self.q.root, &item))))
    }

    fn write_topic(&mut self, name: &str, text: &str) -> bool {
        let file = self.q.tools.join("topics").join(format!("{name}.md"));
        let _ = fs::create_dir_all(self.q.tools.join("topics"));
        let made = fs::OpenOptions::new().write(true).create_new(true).open(file);
        made.and_then(|mut file| file.write_all(text.as_bytes())).is_ok()
    }

    fn gate_wait(&mut self) -> Option<i64> {
        freeze::gate_wait_in(&fs::read_to_string(self.state("queue.log")).unwrap_or_default(), &Zoned::now())
    }

    fn tag_at(&mut self) -> i64 {
        let tag = self.newest_tag();
        if tag.is_empty() { 0 } else { self.git(&["log", "-1", "--format=%ct", &tag]).stdout.trim().parse().unwrap_or(0) }
    }

    fn seconds(&mut self) -> i64 {
        Timestamp::now().as_second()
    }

    /// The shipped item leaves the queue with its commit, or takes its part text and stays; no part text and two or more
    /// parts left: it stays as it is
    fn queue_done(&mut self, folder: &str, title: &str, sha: &str) -> String {
        let names = self.q.exact(folder, title);
        let [name] = names.as_slice() else {
            let why = if names.is_empty() { "no queued item has that title".to_string() } else { format!("{} queued items have that title", names.len()) };
            self.say(&format!("  could not mark {title} done: {why}")); // a try again cannot help: said, settled
            return String::new();
        };
        let part = self.state("items").join(format!("{folder}-{}.item", slug_of(title))); // the whole new text its build wrote
        if part.exists() {
            if let Err(refused) = queuedir_on(&self.q, &["replace", folder, name, &part.display().to_string()]) {
                self.say(&format!("  {refused}"));
            }
            let _ = fs::remove_file(&part);
            return String::new();
        }
        if not_last_part(&self.words(folder, name).unwrap_or_default()) {
            self.say(&format!("  '{title}' has parts left and its build wrote no part text: it stays queued")); // not the last part
            return String::new();
        }
        match queuedir_on(&self.q, &["done", folder, name, &short(sha)]) {
            Ok(_) => String::new(),
            Err(refused) => {
                self.say(&format!("  {refused}"));
                "the queue folder did not take it (see queue.log)".to_string()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_session_in_this_process_is_no_runner_and_the_name_comes_back() {
        std::env::set_var("QUEUE_BY", BY_RUNNER); // this test's process only (nextest: one each)
        assert_eq!(as_no_runner(|| std::env::var("QUEUE_BY").ok()), None);
        assert!(runner_named(), "the ship's own queue moves after the replay are the runner's again");
        std::env::set_var("QUEUE_BY", "the groom"); // another's name is not ours to take off
        assert_eq!(as_no_runner(|| std::env::var("QUEUE_BY").ok()).as_deref(), Some("the groom"));
    }

    #[test]
    fn the_merge_drivers_are_the_programs_own_parts() {
        let pairs = drivers(Path::new("/t"));
        let lines: Vec<&String> = pairs.iter().filter(|pair| pair.contains(".driver=/")).collect();
        assert_eq!(lines, ["merge.changelog.driver=/t/board-window/target/release/prw-dev run changelog-merge %O %A %B", "merge.ratchet.driver=/t/board-window/target/release/prw-dev run ratchet-merge %O %A %B"]);
    }

    /// A part's command line, as ps shows it
    fn line_of(part: &Command) -> String {
        let words: Vec<String> = part.get_args().map(|word| word.to_string_lossy().to_string()).collect();
        format!("{} {}", part.get_program().to_string_lossy(), words.join(" "))
    }

    #[test]
    fn the_readers_find_the_parts_this_program_starts_of_its_own() {
        use crate::reader::procs::{sessions_in, ship_run, Proc};
        let w = Real::on(Queue::at(Path::new("/t/dev")), Lane::of("", "", "", "")); // a made-up folder: nothing is read there
        let proc = |pid: &str, words: &[&str]| Proc { pid: pid.into(), ppid: "1".into(), secs: 60, command: line_of(&w.own_part(words)) };
        let table = vec![proc("7", &["ship", "abc1234def", "/x/answer", "A title"]), proc("8", &["live", "/t/dev/sessions/1-doctor.txt", "doctor"])];
        let pids = table.iter().map(|p| p.pid.clone()).collect();
        assert_eq!(ship_run(&table, &pids), Some(("abc1234def".to_string(), 60, "7".to_string())), "the board's ship");
        assert_eq!(sessions_in(&table, &pids), [("/t/dev/sessions/1-doctor.txt".to_string(), "doctor".to_string())], "the session's live");
        let life = crate::watchdog::look::life_files(&table, &pids); // the watchdog's ship, in this tools folder
        assert!(life.contains(&"/t/dev/sessions/tests-abc1234.log".to_string()), "{life:?}");
        let doctor = Regex::new(&crate::control::restart::doctor_pattern(Path::new("/t/dev"))).unwrap(); // the restart's look for a doctor
        assert!(doctor.is_match(&table[1].command), "{}", table[1].command);
    }

    #[test]
    fn a_clash_under_the_ship_lock_names_that_lock_to_its_session() {
        let w = Real::on(Queue::at(Path::new("/t/dev")), Lane::of("", "", "", "")); // a made-up folder: nothing is read there
        assert_eq!(w.clash_flags(true).held.as_deref(), Some("/t/dev/state/.ship.lock"));
        assert_eq!(w.clash_flags(false).held, None); // the build loop's replay: the lock its own caller holds, if any (HELD)
    }
}
