// The error watch's and the errors loop's world, read and written for real: PR Watch's public command (prw), the runners' own red
// errors from the board's read in this process (progress::data, runner.rs), state/.errors-told.json (what was told, when the
// last batch went), state/errors.json (store.rs), state/health.json, queue-add in this process for an item that came back,
// queue.log, a Claude session in the clone, one line to the dev chat per decided record. One call at a time: under a lock
// beside .errors-told.json, the one node's tool took. Twin of runner/ts/tools/errorwatch.mjs and errorsworld.mjs, which are gone.
use super::runner::runner_errors;
use super::store::{entries_of, kept, Entry};
use super::watch::{self, Told, WatchWorld};
use super::ErrorsWorld;
use crate::cmds::livestream::py_json;
use crate::cmds::{files, healthcheck, queueadd};
use crate::control::holds::{self, ALL};
use crate::control::start::STOPPED;
use crate::session::world::{tell_dev, Flags};
use crate::session::{cmd as session, Opts};
use crate::ship::world::{line_out, output_within, Real as Ship};
use jiff::Zoned;
use serde_json::{json, Value};
use std::fs;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

const TAG: &str = "errors: "; // its queue.log lines
const LOOK: u64 = 30; // seconds a nap sleeps at a time: Stop ends it within that
const PRW_LIMIT: Duration = Duration::from_secs(60); // what PR Watch's command has to answer

/// The world of one tools folder. `unread`: why PR Watch's errors could not be read, as said last; `out` and `errs`: what a
/// call printed and what it failed with, for the command to print or the devboard to show
pub struct Real {
    pub ship: Ship,
    unread: Option<String>,
    pub out: Vec<String>,
    pub errs: Vec<String>,
}

/// The triage session's flags: its lines tagged as the loop's, and no runner's own Pause holds it (the loop is no runner)
pub fn flags() -> Flags {
    Flags { tag: Some(TAG.to_string()), pauses: Some(String::new()), ..Flags::default() }
}

fn json_in(path: &Path) -> Option<Value> {
    fs::read_to_string(path).ok().and_then(|text| serde_json::from_str(&text).ok())
}

impl Real {
    /// No runner: no LANE names it, so no runner's own Pause holds it
    pub fn at(tools: &Path) -> Real {
        Real { ship: Ship::at(tools, ""), unread: None, out: vec![], errs: vec![] }
    }

    /// `f` under the error watch's lock; a lock that cannot be made is a failed call
    pub fn locked<T: Default>(&mut self, f: impl FnOnce(&mut Real) -> T) -> T {
        let lock = self.ship.state(".errors-told.json.lock.d");
        match files::with_lock(&lock, || f(self)) {
            Ok(done) => done,
            Err(why) => {
                self.errs.push(format!("errorwatch: {}: {why}", lock.display()));
                T::default()
            }
        }
    }

    fn log(&self, line: &str) {
        line_out(&self.ship.q.tools, TAG, line, self.ship.loud);
    }
}

impl WatchWorld for Real {
    fn now(&mut self) -> Zoned {
        Zoned::now()
    }

    /// ~/.local/bin/prw when it is there (the runner's tmux may lack that folder on its PATH), within 60 s
    fn ctl(&mut self, args: &[String]) -> (i32, String) {
        let own = PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/bin/prw");
        let prw = if own.exists() { own } else { PathBuf::from("prw") };
        match output_within(Command::new(prw).args(args), PRW_LIMIT) {
            Ok(Some(ran)) => ran.status.code().map_or((2, String::new()), |code| (code, String::from_utf8_lossy(&ran.stdout).to_string())),
            _ => (2, String::new()), // not installed, too slow
        }
    }

    fn told(&mut self) -> Option<Told> {
        let found = json_in(&self.ship.state(".errors-told.json"))?;
        let record = found.as_object().filter(|record| !record.is_empty())?;
        Some(Told { told: record.get("told").and_then(Value::as_object).cloned().unwrap_or_default(), sent: record.get("sent").cloned().unwrap_or(Value::Null) })
    }

    /// As Python's json.dump wrote it: ", " and ": "
    fn save_told(&mut self, told: &Told) {
        let path = self.ship.state(".errors-told.json");
        let _ = path.parent().map(fs::create_dir_all);
        let _ = files::put_beside(&path, &py_json(&json!({"told": told.told, "sent": told.sent})));
    }

    fn store(&mut self) -> Vec<Entry> {
        entries_of(&json_in(&self.ship.state("errors.json")).unwrap_or(Value::Null))
    }

    /// The newest 200, put in place whole
    fn save_store(&mut self, entries: &[Entry]) {
        let path = self.ship.state("errors.json");
        let _ = path.parent().map(fs::create_dir_all);
        let ms = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default().as_millis();
        let tmp = path.with_file_name(format!(".errors.json.{}.{ms}.tmp", std::process::id()));
        let list = Value::Array(kept(entries).iter().cloned().map(Value::Object).collect());
        let _ = files::put(&path, &tmp, &files::pretty(&list));
    }

    fn health(&mut self) -> Option<Value> {
        json_in(&self.ship.state("health.json"))
    }

    /// Said in queue.log once while the reason is the same
    fn read_failed(&mut self, why: Option<&str>) {
        if let Some(why) = why.filter(|why| self.unread.as_deref() != Some(why)) {
            self.log(&format!("PR Watch's errors cannot be read: {why}"));
        }
        self.unread = why.map(String::from);
    }

    fn read(&mut self, path: &str) -> Result<String, String> {
        fs::read_to_string(path).map_err(|why| format!("{path}: {why}"))
    }

    fn write(&mut self, path: &str, text: &str) -> Result<(), String> {
        fs::write(path, text).map_err(|why| format!("{path}: {why}"))
    }

    /// In this process, with no fold question
    fn queue_add(&mut self, name: &str, item: &str) -> (i32, String) {
        let told = queueadd::add_on(&self.ship.q, &[name.to_string(), item.to_string(), "--force".to_string()]);
        (told.code, format!("{}{}", told.out, told.err).trim().to_string())
    }

    /// The board read in this process; a read that fails closes nothing
    fn runner_errors(&mut self) -> Option<Vec<Value>> {
        let tools = self.ship.q.tools.clone();
        let data = catch_unwind(AssertUnwindSafe(|| crate::progress::data(&tools))).ok()?;
        Some(runner_errors(&data, &Zoned::now()))
    }

    fn print(&mut self, line: &str) {
        self.out.push(line.to_string());
    }

    fn fail(&mut self, line: &str) {
        self.errs.push(line.to_string());
    }
}

impl ErrorsWorld for Real {
    fn tools(&self) -> String {
        self.ship.q.tools.display().to_string()
    }

    fn repo(&self) -> String {
        self.ship.q.repo.display().to_string()
    }

    fn stopped(&mut self) -> bool {
        self.ship.state(STOPPED).is_file()
    }

    /// The top Pause only: the loop is no runner, so no runner's own Pause holds it
    fn paused(&mut self) -> bool {
        holds::read(&self.ship.q.tools.join("state")).paused.contains_key(ALL)
    }

    /// 30 s at a time (a shorter nap, as long as it is)
    fn nap(&mut self, seconds: u64) {
        let mut looks = seconds.div_ceil(LOOK);
        while looks > 0 && !self.stopped() {
            std::thread::sleep(Duration::from_secs(LOOK.min(seconds)));
            looks -= 1;
        }
    }

    /// Green when health.json is younger than 90 s, else it checks now
    fn red(&mut self) -> Option<String> {
        let health = healthcheck::look(&self.ship.q.tools, Some(90.0));
        (!health.green).then(|| healthcheck::health_line(&health))
    }

    fn take(&mut self) -> Vec<Value> {
        let taken = self.locked(|w| watch::take(w));
        self.said_failed();
        taken
    }

    fn untake(&mut self, ids: &[String]) {
        self.locked(|w| watch::untake(w, ids));
        self.said_failed();
    }

    fn settle(&mut self, ids: &[String]) -> String {
        let told = self.locked(|w| watch::settle(w, ids));
        self.said_failed();
        told
    }

    fn lines(&mut self, ids: &[String]) -> Vec<String> {
        let lines = self.locked(|w| watch::lines(w, ids));
        self.said_failed();
        lines
    }

    fn tell(&mut self, line: &str) {
        if let Some(why) = tell_dev(&self.ship, line) {
            self.log(&format!("dev chat not told: {why}"));
        }
    }

    fn session(&mut self, task: &str, label: &str) -> String {
        let (tools, repo) = (self.ship.q.tools.clone(), self.ship.q.repo.clone());
        session::start_as(&tools, &repo, task, label, Opts::default(), flags()).result
    }

    fn say(&mut self, line: &str) {
        self.log(line);
    }
}

impl Real {
    /// What a call of the loop failed with goes to queue.log, as the tool's errors did
    fn said_failed(&mut self) {
        for line in std::mem::take(&mut self.errs) {
            self.log(&line);
        }
    }
}
