use super::runner::RunnerErrors;
use super::store::{Entry, Store};
use super::watch::{ErrorWatch, GiveBack, Told, WatchWorld, CHECKED, CHECK_FRESH, CHECK_NOW};
use super::ErrorsWorld;
use crate::cmds::devhome::DevHome;
use crate::cmds::livestream::py_json;
use crate::cmds::{files, healthcheck, queueadd};
use crate::control::holds::{Holds, ALL};
use crate::control::runners::ERRORS;
use crate::error::IoAt;
use crate::loops::cmd::LoopCmd;
use crate::loops::pass::Pass;
use crate::reader::holds::{iso, pause_id};
use crate::session::cmd::SessionCmd;
use crate::session::flags::Flags;
use crate::session::Opts;
use crate::ship::process::Process;
use crate::ship::prw::Prw;
use crate::ship::world::Real as Ship;
use crate::Error;
use jiff::Zoned;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;
use std::process::Command;
use std::time::Duration;

const TAG: &str = "errors: ";
const PRW_LIMIT: Duration = Duration::from_secs(60);
const LOOK: u64 = 30;

pub struct Real {
    pub ship: Ship,
    unread: Option<String>,
    pub out: Vec<String>,
    pub errs: Vec<String>,
}
impl Real {
    pub fn flags() -> Flags {
        Flags {
            tag: Some(TAG.to_string()),
            pauses: Some(String::new()),
            ..Flags::default()
        }
    }

    pub fn held_by_you(paused: &BTreeMap<String, crate::control::holds::Pause>) -> bool {
        paused.contains_key(ALL) || paused.contains_key(pause_id("triage"))
    }

    pub fn cut_by_pause(state: &Path) -> bool {
        Holds::shown(state).paused.contains_key(ALL)
    }

    fn json_in(path: &Path) -> Option<Value> {
        fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
    }

    pub fn at(tools: &Path) -> Real {
        Real {
            ship: Ship::at(tools, ""),
            unread: None,
            out: vec![],
            errs: vec![],
        }
    }

    pub fn locked<T: Default>(&mut self, f: impl FnOnce(&mut Real) -> T) -> T {
        let lock = self.ship.state(".errors-told.json.lock.d");
        match files::with_lock(&lock, || f(self)) {
            Ok(done) => done,
            Err(why) => {
                self.errs
                    .push(format!("errorwatch: {}: {why}", lock.display()));
                T::default()
            }
        }
    }

    fn log(&self, line: &str) {
        Ship::line_out(&self.ship.q.tools, TAG, line, self.ship.loud);
    }

    fn said_failed(&mut self) {
        for line in std::mem::take(&mut self.errs) {
            self.log(&line);
        }
    }

    fn has_check_request(&self) -> bool {
        self.ship.state(CHECK_NOW).is_file()
    }
}

impl WatchWorld for Real {
    fn now(&mut self) -> Zoned {
        Zoned::now()
    }

    fn ctl(&mut self, args: &[String]) -> (i32, String) {
        let prw = Prw::path(&self.ship.q.tools);
        match Process::output_within(Command::new(prw).args(args), PRW_LIMIT) {
            Ok(Some(ran)) => ran.status.code().map_or((2, String::new()), |code| {
                (code, String::from_utf8_lossy(&ran.stdout).to_string())
            }),
            _ => (2, String::new()),
        }
    }

    fn told(&mut self) -> Option<Told> {
        let found = Self::json_in(&self.ship.state(".errors-told.json"))?;
        let record = found.as_object().filter(|record| !record.is_empty())?;
        Some(Told {
            told: record
                .get("told")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default(),
            sent: record.get("sent").cloned().unwrap_or(Value::Null),
        })
    }

    fn save_told(&mut self, told: &Told) {
        let path = self.ship.state(".errors-told.json");
        if let Some(parent) = path.parent() {
            if let Err(err) = fs::create_dir_all(parent) {
                eprintln!("errors: could not create {}: {err}", parent.display());
            }
        }
        if let Err(err) = files::put_unique(
            &path,
            &py_json(&json!({"told": told.told, "sent": told.sent})),
        ) {
            eprintln!("errors: could not write {}: {err}", path.display());
        }
    }

    fn store(&mut self) -> Vec<Entry> {
        Store::entries_of(&Self::json_in(&self.ship.state("errors.json")).unwrap_or(Value::Null))
    }

    fn save_store(&mut self, entries: &[Entry]) {
        let path = self.ship.state("errors.json");
        if let Some(parent) = path.parent() {
            if let Err(err) = fs::create_dir_all(parent) {
                eprintln!("errors: could not create {}: {err}", parent.display());
            }
        }
        let list = Value::Array(
            Store::kept(entries)
                .iter()
                .cloned()
                .map(Value::Object)
                .collect(),
        );
        if let Err(err) = files::put_unique(&path, &files::pretty(&list)) {
            eprintln!("errors: could not write {}: {err}", path.display());
        }
    }

    fn health(&mut self) -> Option<Value> {
        Self::json_in(&self.ship.state("health.json"))
    }

    fn read_failed(&mut self, why: Option<&str>) {
        if let Some(why) = why.filter(|why| self.unread.as_deref() != Some(why)) {
            self.log(&format!("PR Watch's errors cannot be read: {why}"));
        }
        self.unread = why.map(String::from);
    }

    fn read(&mut self, path: &str) -> Result<String, Error> {
        fs::read_to_string(path).at(path)
    }

    fn write(&mut self, path: &str, text: &str) -> Result<(), Error> {
        fs::write(path, text).at(path)
    }

    fn queue_add(&mut self, item: &str) -> (i32, String) {
        let told = queueadd::add_on(&self.ship.q, &[item.to_string(), "--force".to_string()]);
        (
            told.code,
            format!("{}{}", told.out, told.err).trim().to_string(),
        )
    }

    fn runner_errors(&mut self) -> Option<Vec<Value>> {
        let tools = self.ship.q.tools.clone();
        let data =
            catch_unwind(AssertUnwindSafe(|| crate::progress::Progress::data(&tools))).ok()?;
        Some(RunnerErrors::of(&data, &Zoned::now()))
    }

    fn request_check(&mut self) {
        let path = self.ship.state(CHECK_NOW);
        if let Some(parent) = path.parent() {
            if let Err(err) = fs::create_dir_all(parent) {
                eprintln!("errors: could not create {}: {err}", parent.display());
            }
        }
        if let Err(err) = files::put_unique(&path, &Store::at(&self.now())) {
            eprintln!("errors: could not write {}: {err}", path.display());
        }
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
        self.ship.q.branch.repo.display().to_string()
    }

    fn stopped(&mut self) -> bool {
        LoopCmd::stopped(&self.ship.q.tools)
    }

    fn paused(&mut self) -> bool {
        Holds::bars(
            &DevHome::of(&self.ship.q.tools).join("state"),
            pause_id("triage"),
        )
        .is_some()
    }

    fn nap(&mut self, seconds: u64) {
        let mut looks = seconds.div_ceil(LOOK);
        while looks > 0 && !self.stopped() && !self.has_check_request() {
            std::thread::sleep(Duration::from_secs(LOOK.min(seconds)));
            looks -= 1;
        }
    }

    fn red(&mut self) -> Option<String> {
        let health = healthcheck::look(&self.ship.q.tools, Some(90.0));
        (!health.green).then(|| healthcheck::health_line(&health))
    }

    fn check_requested(&mut self) -> bool {
        let path = self.ship.state(CHECK_NOW);
        let Ok(text) = fs::read_to_string(&path) else {
            return false;
        };
        let fresh = iso(text.trim()).is_some_and(|at| {
            self.now().timestamp().duration_since(at).as_secs_f64() < CHECK_FRESH
        });
        if !fresh {
            if let Err(err) = fs::remove_file(&path) {
                if err.kind() != std::io::ErrorKind::NotFound {
                    eprintln!("errors: could not remove {}: {err}", path.display());
                }
            }
        }
        fresh
    }

    fn finish_check(&mut self, count: usize) {
        if let Err(err) = fs::remove_file(self.ship.state(CHECK_NOW)) {
            if err.kind() != std::io::ErrorKind::NotFound {
                eprintln!("errors: could not remove {CHECK_NOW}: {err}");
            }
        }
        let path = self.ship.state(CHECKED);
        if let Some(parent) = path.parent() {
            if let Err(err) = fs::create_dir_all(parent) {
                eprintln!("errors: could not create {}: {err}", parent.display());
            }
        }
        if let Err(err) = files::put_unique(
            &path,
            &py_json(&json!({"at": Store::at(&self.now()), "new": count})),
        ) {
            eprintln!("errors: could not write {}: {err}", path.display());
        }
    }

    fn take(&mut self, check_now: bool) -> Vec<Value> {
        let taken = self.locked(|w| ErrorWatch::take(w, check_now));
        self.said_failed();
        taken
    }

    fn untake(&mut self, ids: &[String]) {
        self.locked(|w| ErrorWatch::untake(w, ids, &GiveBack::default()));
        self.said_failed();
    }

    fn settle(&mut self, ids: &[String], back: &GiveBack) -> String {
        let told = self.locked(|w| ErrorWatch::settle(w, ids, back));
        self.said_failed();
        told
    }

    fn session(&mut self, task: &str, label: &str) -> String {
        let (tools, repo) = (self.ship.q.tools.clone(), self.ship.q.branch.repo.clone());
        let state = DevHome::of(&tools).join("state");
        let mut over = || Self::cut_by_pause(&state);
        let opts = Opts {
            no_source_wait: true,
            over: Some(&mut over),
            ..Opts::default()
        };
        SessionCmd::start_as(&tools, &repo, task, label, opts, Self::flags()).result
    }

    fn say(&mut self, line: &str) {
        self.log(line);
    }

    fn code(&mut self) -> String {
        Pass::own_code()
    }

    fn restart_me(&mut self) {
        crate::control::World::ask_restart(&self.ship.q.tools, &[ERRORS]);
    }
}
