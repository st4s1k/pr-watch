// The shipping's world, read and written for real (twin of the park and release parts of runner/ts/shipworld.mjs, with
// macworld.mjs's `macWaits` and prw.ts's `readOf`): git in the clone, the ship lock state/.ship.lock, the queue folder,
// bin/release.sh in the work folder `release`, PR Watch's own word for the sessions that wait (`prw mac-waits --json`, never
// its files or code).
use super::hold::{hold, note_of, LockWorld, Step};
use super::macwait::{waits_of, MacWait};
use super::release::{keep_failed, ships};
use super::{Lane, World};
use crate::cmds::{files, lanemark, queuedir};
use crate::queue::git::Ran;
use crate::queue::text::slug_of;
use crate::queue::{now, Queue};
use crate::reader::testsjob::newest_release;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

const LOCK: &str = ".ship.lock";
const KIND: &str = ".release-kind"; // the bump the pushes since the newest tag asked for
const ASK_LIMIT: Duration = Duration::from_secs(10); // what the mac-waits command has to answer
const ASKED: &str = "prw mac-waits --json";
const VERSION: i64 = 1; // the JSON version the dev tools read
const SSH_NOISE: [&str; 3] = ["post-quantum", "store now", "upgraded"]; // the SSH warnings git passes on

/// What the runner takes from its environment and a command it runs must not get (twin of `TAKEN` in runner/ts/world.mjs)
const TAKEN: [&str; 18] = [
    "LANE", "BUILDER", "HELD", "WHO", "FIRST", "T", "S", "LOG", "TAG", "DEV", "REPO", "TEST", "W", "FIX", "SHIPPED", "PR_WATCH_REPO", "PR_WATCH_WORK", "PR_WATCH_TOOLS",
];

/// The real world of one tools folder: its queue (and the git it runs in the clone), the runner that ships and the work folders
/// (a release is cut in `release` there). `loud`: each queue.log line is printed too; `said`: the lines said so far
pub struct Real {
    pub q: Queue,
    pub lane: Lane,
    pub work: PathBuf,
    pub loud: bool,
    pub said: Vec<String>,
}

/// A queue.log line with the lane's tag, printed too when `loud`
fn line_out(tools: &Path, tag: &str, line: &str, loud: bool) {
    files::say(tools, &format!("{tag}{line}"));
    if loud {
        println!("{} {tag}{line}", now());
    }
}

/// What `prw mac-waits --json` gave: its JSON, or why it gave none. `status`: none when a signal ended it
fn read_of(status: Option<i32>, stdout: &str, stderr: &str) -> Result<Value, String> {
    if status != Some(0) {
        let why = stderr.lines().map(str::trim).find(|l| !l.is_empty()).map(|l| format!(": {l}")).unwrap_or_default();
        return Err(format!("{ASKED} failed (exit {}){why}", status.map_or("null".to_string(), |s| s.to_string())));
    }
    let json: Value = serde_json::from_str(stdout).map_err(|_| format!("{ASKED} printed no JSON"))?;
    if json["version"].as_i64() != Some(VERSION) {
        let version = json.get("version").map_or("undefined".to_string(), Value::to_string);
        return Err(format!("{ASKED} is version {version}, the dev tools read {VERSION}"));
    }
    Ok(json)
}

/// `prw mac-waits --json` run with 10 s to answer
fn ask_prw(prw: &Path) -> Result<Value, String> {
    let did_not = |why: &dyn std::fmt::Display| format!("{ASKED} did not run ({why})");
    let child = Command::new(prw).args(["mac-waits", "--json"]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn();
    let child = child.map_err(|e| if e.kind() == std::io::ErrorKind::NotFound { "prw is not found".to_string() } else { did_not(&e) })?;
    let pid = child.id();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || drop(tx.send(child.wait_with_output())));
    match rx.recv_timeout(ASK_LIMIT) {
        Ok(Ok(out)) => read_of(out.status.code(), &String::from_utf8_lossy(&out.stdout), &String::from_utf8_lossy(&out.stderr)),
        Ok(Err(e)) => Err(did_not(&e)),
        Err(_) => {
            // SAFETY: SIGKILL to the child this function started and still waits for
            unsafe { libc::kill(pid as i32, libc::SIGKILL) };
            Err(did_not(&"no answer in 10 s"))
        }
    }
}

impl Real {
    /// The world of this queue and runner, each line printed
    pub fn on(q: Queue, lane: Lane) -> Real {
        // the work folders: PR_WATCH_WORK, else pr-watch-work beside the clone; setup's link to pr-watch-work.noindex: the real folder
        let named = std::env::var_os("PR_WATCH_WORK").filter(|v| !v.is_empty()).map(PathBuf::from);
        let work = named.unwrap_or_else(|| q.repo.parent().unwrap_or(&q.repo).join("pr-watch-work"));
        let work = fs::canonicalize(&work).unwrap_or(work);
        Real { q, lane, work, loud: true, said: vec![] }
    }

    /// The world of this tools folder: the runner is LANE's (BUILDER its second builder, WHO another name in a lock); `folder`:
    /// the queue folder a park looks in, "" for the lane's own
    pub fn at(tools: &Path, folder: &str) -> Real {
        let env = |name: &str| std::env::var(name).unwrap_or_default();
        Real::on(Queue::at(tools), Lane::of(&env("LANE"), &env("BUILDER"), &env("WHO"), folder))
    }

    fn state(&self, name: &str) -> PathBuf {
        self.q.tools.join("state").join(name)
    }

    /// git in the clone
    fn git(&self, args: &[&str]) -> Ran {
        self.q.run(&self.q.repo, args, "")
    }

    /// What that git printed, trimmed
    fn out(&self, args: &[&str]) -> String {
        self.git(args).stdout.trim().to_string()
    }

    fn release_log(&self, version: &str) -> PathBuf {
        self.q.tools.join("sessions").join(format!("release-{version}.log"))
    }
}

impl World for Real {
    fn hold(&mut self, what: &str, next: &str) {
        let _ = fs::create_dir_all(self.state(""));
        let stopped = self.state(crate::control::start::STOPPED);
        let (tools, tag, loud) = (&self.q.tools, &self.lane.tag, self.loud);
        let w = LockWorld {
            stopped: &|| fs::read_to_string(&stopped).unwrap_or_default(),
            alive: &|pid| pid.parse::<i32>().is_ok_and(|p| p > 0 && files::alive(p)),
            sleep: &|seconds| std::thread::sleep(Duration::from_secs(seconds)),
            say: &|line| line_out(tools, tag, line, loud),
        };
        // its holder: this process, so one that died lets go
        hold(&self.state(LOCK), &std::process::id().to_string(), &Step { who: &self.lane.who, what, next }, &w);
    }

    fn let_go(&mut self) {
        let _ = fs::remove_dir_all(self.state(LOCK));
    }

    fn fetch(&mut self) {
        let ran = self.git(&["fetch", "-q", "origin"]);
        if self.loud {
            let said = format!("{}{}", ran.stdout, ran.stderr);
            said.lines().filter(|l| !l.is_empty() && !SSH_NOISE.iter().any(|noise| l.contains(noise))).for_each(|l| println!("{l}"));
        }
    }

    fn main_head(&mut self) -> String {
        self.out(&["rev-parse", "origin/main"])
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
        for name in TAKEN {
            script.env_remove(name);
        }
        script.env("CARGO_INCREMENTAL", "0").env("RELEASE_TESTS", format!("test \"$(git rev-parse HEAD)\" = {sha}"));
        script.status().is_ok_and(|s| s.success())
    }

    fn keep_failed(&mut self, version: &str) -> String {
        keep_failed(&self.release_log(version), jiff::Timestamp::now()).display().to_string()
    }

    fn mac_waits(&mut self) -> Result<Vec<MacWait>, String> {
        let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/bin/prw");
        let prw = if home.exists() { home } else { PathBuf::from("prw") }; // the runner's tmux may lack ~/.local/bin on its PATH
        waits_of(&ask_prw(&prw)?)
    }
}
