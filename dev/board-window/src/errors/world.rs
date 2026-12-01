use super::runner::RunnerErrors;
use super::store::{Entry, Store};
use super::watch::{ErrorWatch, Told, WatchWorld};
use super::ErrorsWorld;
use crate::cmds::devhome::DevHome;
use crate::cmds::livestream::py_json;
use crate::cmds::{files, healthcheck, queueadd};
use crate::control::holds::{Holds, ALL};
use crate::control::runners::ERRORS;
use crate::error::IoAt;
use crate::loops::cmd::LoopCmd;
use crate::loops::pass::Pass;
use crate::reader::holds::pause_id;
use crate::session::cmd::SessionCmd;
use crate::session::flags::Flags;
use crate::session::Opts;
use crate::ship::process::Process;
use crate::ship::world::Real as Ship;
use crate::Error;
use jiff::Zoned;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

const TAG: &str = "errors: ";
const PRW_LIMIT: Duration = Duration::from_secs(60);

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

    pub fn held_by_you(paused: &BTreeMap<String, String>) -> bool {
        paused.contains_key(ALL) || paused.contains_key(pause_id("triage"))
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
}

impl WatchWorld for Real {
    fn now(&mut self) -> Zoned {
        Zoned::now()
    }

    fn ctl(&mut self, args: &[String]) -> (i32, String) {
        let own =
            PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/bin/prw");
        let prw = if own.exists() {
            own
        } else {
            PathBuf::from("prw")
        };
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
        let _ = path.parent().map(fs::create_dir_all);
        let _ = files::put_beside(
            &path,
            &py_json(&json!({"told": told.told, "sent": told.sent})),
        );
    }

    fn store(&mut self) -> Vec<Entry> {
        Store::entries_of(&Self::json_in(&self.ship.state("errors.json")).unwrap_or(Value::Null))
    }

    fn save_store(&mut self, entries: &[Entry]) {
        let path = self.ship.state("errors.json");
        let _ = path.parent().map(fs::create_dir_all);
        let ms = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        let tmp = path.with_file_name(format!(".errors.json.{}.{ms}.tmp", std::process::id()));
        let list = Value::Array(
            Store::kept(entries)
                .iter()
                .cloned()
                .map(Value::Object)
                .collect(),
        );
        let _ = files::put(&path, &tmp, &files::pretty(&list));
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

    fn queue_add(&mut self, name: &str, item: &str) -> (i32, String) {
        let told = queueadd::add_on(
            &self.ship.q,
            &[name.to_string(), item.to_string(), "--force".to_string()],
        );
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
        Self::held_by_you(&Holds::read(&DevHome::of(&self.ship.q.tools).join("state")).paused)
    }

    fn nap(&mut self, seconds: u64) {
        LoopCmd::nap(&self.ship.q.tools, seconds);
    }

    fn red(&mut self) -> Option<String> {
        let health = healthcheck::look(&self.ship.q.tools, Some(90.0));
        (!health.green).then(|| healthcheck::health_line(&health))
    }

    fn take(&mut self) -> Vec<Value> {
        let taken = self.locked(|w| ErrorWatch::take(w));
        self.said_failed();
        taken
    }

    fn untake(&mut self, ids: &[String]) {
        self.locked(|w| ErrorWatch::untake(w, ids));
        self.said_failed();
    }

    fn settle(&mut self, ids: &[String]) -> String {
        let told = self.locked(|w| ErrorWatch::settle(w, ids));
        self.said_failed();
        told
    }

    fn lines(&mut self, ids: &[String]) -> Vec<String> {
        let lines = self.locked(|w| ErrorWatch::lines(w, ids));
        self.said_failed();
        lines
    }

    fn tell(&mut self, line: &str) {
        if let Some(why) = self.ship.tell_dev(line) {
            self.log(&format!("dev chat not told: {why}"));
        }
    }

    fn session(&mut self, task: &str, label: &str) -> String {
        let (tools, repo) = (self.ship.q.tools.clone(), self.ship.q.branch.repo.clone());
        SessionCmd::start_as(&tools, &repo, task, label, Opts::default(), Self::flags()).result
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

#[cfg(test)]
#[path = "tests/world.rs"]
mod tests;
