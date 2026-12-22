pub mod awaited;
mod world;

use super::brokentests::Broken;
use super::systemsrun::error_beside_tests;
use crate::actionsapi::{EndedRun, Job};
use crate::error::Error;
use crate::ship::{cicheck, short};
use crate::signals::Signals;
use crate::testsjob::actions;
use awaited::{named, resolved};
use serde_json::Value;
use std::fmt::{self, Display, Write as _};
use std::path::{Path, PathBuf};
use world::Real;

const LIMIT: u64 = 60 * 60;
const FIND: u64 = 120;
const FIND_EVERY: u64 = 10;
const POLL: u64 = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum System {
    Linux,
    Windows,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Asked {
    LandingCheck,
    Tests(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    Green,
    Fails,
    Stopped,
    TimedOut,
    Skipped(String),
}

pub struct TestRun {
    pub system: System,
    pub asked: Asked,
    pub lane: String,
    pub folder: PathBuf,
}

pub trait TestWorld {
    fn head(&mut self) -> Result<String, Error>;
    fn dirty(&mut self) -> Result<bool, Error>;
    fn push(&mut self, sha: &str, branch: &str) -> Result<(), Error>;
    fn drop_branch(&mut self, branch: &str) -> Result<(), Error>;
    fn dispatch(&mut self, branch: &str, system: &str, tests: &str) -> Result<(), Error>;
    fn runs(&mut self, workflow: &str, sha: &str, branch: &str) -> Result<Vec<String>, Error>;
    fn ended(&mut self, run: &str) -> Result<Option<EndedRun>, Error>;
    fn log(&mut self, job: &str) -> Result<String, Error>;
    fn keep_logs(&mut self, logs: &str);
    fn cancel(&mut self, run: &str);
    fn stopped(&mut self) -> bool;
    fn pause(&mut self, seconds: u64);
    fn now(&mut self) -> u64;
    fn say(&mut self, line: &str);
}

pub fn runs_of_commit(run: &Value) -> bool {
    !run["head_branch"].as_str().is_some_and(System::owns_branch)
}

impl System {
    const ALL: [System; 2] = [System::Linux, System::Windows];

    pub fn word(self) -> &'static str {
        match self {
            System::Linux => "Linux",
            System::Windows => "Windows",
        }
    }

    fn input(self) -> &'static str {
        match self {
            System::Linux => "linux",
            System::Windows => "windows",
        }
    }

    pub fn command(self) -> &'static str {
        match self {
            System::Linux => "linux-test",
            System::Windows => "windows-test",
        }
    }

    fn usage(self) -> &'static str {
        match self {
            System::Linux => "usage: prw-dev run linux-test <worktree> ['<nextest filter>']",
            System::Windows => "usage: prw-dev run windows-test <worktree> '<nextest filter>'",
        }
    }

    pub fn owns_branch(branch: &str) -> bool {
        System::ALL.iter().any(|system| {
            branch
                .strip_prefix(system.command())
                .is_some_and(|rest| rest.starts_with('/'))
        })
    }

    fn asked(self, words: &[String]) -> Option<Asked> {
        match (self, words) {
            (System::Linux, []) => Some(Asked::LandingCheck),
            (_, [filter]) if !filter.trim().is_empty() => Some(Asked::Tests(filter.clone())),
            _ => None,
        }
    }

    pub fn main(self, tools: &Path, args: &[String]) -> i32 {
        let (words, log) = match args {
            [words @ .., here, log] if here == "--here" => (words, Some(PathBuf::from(log))),
            words => (words, None),
        };
        let run = words.split_first().and_then(|(folder, filter)| {
            Some(TestRun {
                system: self,
                asked: self.asked(filter)?,
                lane: std::env::var("LANE").unwrap_or_default(),
                folder: resolved(folder),
            })
        });
        match (run, log) {
            (None, _) => {
                eprintln!("{}", self.usage());
                2
            }
            (Some(run), None) => awaited::in_session(run, tools),
            (Some(run), Some(log)) => run.here(tools, log),
        }
    }
}

impl Asked {
    fn filter(&self) -> Option<&str> {
        match self {
            Asked::LandingCheck => None,
            Asked::Tests(filter) => Some(filter),
        }
    }

    fn workflow(&self) -> &'static str {
        match self {
            Asked::LandingCheck => cicheck::WORKFLOW,
            Asked::Tests(_) => actions::WORKFLOW,
        }
    }
}

impl Display for Verdict {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Verdict::Green => f.write_str("green"),
            Verdict::Fails => f.write_str("fails"),
            Verdict::Stopped => f.write_str("stopped"),
            Verdict::TimedOut => f.write_str("timed out"),
            Verdict::Skipped(why) => write!(f, "skipped, {why}"),
        }
    }
}

impl TestRun {
    pub fn session(&self) -> String {
        let prefix = format!("prw-{}-", self.system.command());
        named(&prefix, &self.lane, &self.folder)
    }

    pub fn branch(&self) -> String {
        let command = self.system.command();
        let prefix = match self.asked {
            Asked::LandingCheck => format!("{}{command}-", cicheck::BRANCHES),
            Asked::Tests(_) => format!("{command}/"),
        };
        named(&prefix, &self.lane, &self.folder)
    }

    fn here(&self, tools: &Path, log: PathBuf) -> i32 {
        Signals::trap();
        let verdict = self.run(&mut Real::of(tools, &self.folder, log));
        match Signals::seen() {
            0 => i32::from(verdict != Verdict::Green),
            signal => 128 + signal,
        }
    }

    pub fn run(&self, w: &mut dyn TestWorld) -> Verdict {
        let branch = self.branch();
        let verdict = w
            .drop_branch(&branch)
            .and_then(|()| self.ran(w, &branch))
            .unwrap_or_else(|why| Verdict::Skipped(why.to_string()));
        self.say(w, &verdict);
        verdict
    }

    fn say(&self, w: &mut dyn TestWorld, what: &dyn Display) {
        w.say(&format!("{}: {what}", self.system.word()));
    }

    fn ran(&self, w: &mut dyn TestWorld, branch: &str) -> Result<Verdict, Error> {
        let verdict = self.pushed(w, branch);
        if let Err(why) = w.drop_branch(branch) {
            self.say(w, &format!("branch {branch} is still on GitHub: {why}"));
        }
        verdict
    }

    fn pushed(&self, w: &mut dyn TestWorld, branch: &str) -> Result<Verdict, Error> {
        let sha = w.head()?;
        if w.dirty()? {
            let head = short(&sha);
            self.say(
                w,
                &format!("uncommitted changes are not tested, HEAD {head} is"),
            );
        }
        let old = w.runs(self.asked.workflow(), &sha, branch)?;
        w.push(&sha, branch)?;
        if let Some(tests) = self.asked.filter() {
            w.dispatch(branch, self.system.input(), tests)
                .map_err(refused_dispatch)?;
        }
        let run = self.found(w, &sha, branch, &old)?;
        Ok(self.watched(w, &run))
    }

    fn found(
        &self,
        w: &mut dyn TestWorld,
        sha: &str,
        branch: &str,
        old: &[String],
    ) -> Result<String, Error> {
        let until = w.now() + FIND;
        loop {
            let missing = match w.runs(self.asked.workflow(), sha, branch) {
                Ok(runs) => match runs.into_iter().find(|run| !old.contains(run)) {
                    Some(run) => return Ok(run),
                    None => Error::Failed("the run did not start".to_string()),
                },
                Err(why) => why,
            };
            if w.stopped() || w.now() >= until {
                return Err(missing);
            }
            w.pause(FIND_EVERY);
        }
    }

    fn watched(&self, w: &mut dyn TestWorld, run: &str) -> Verdict {
        let until = w.now() + LIMIT;
        loop {
            if w.stopped() {
                w.cancel(run);
                return Verdict::Stopped;
            }
            let unread = match w.ended(run) {
                Ok(Some(ended)) => return self.finished(w, &ended),
                Ok(None) => None,
                Err(why) => Some(why),
            };
            if w.now() + POLL > until {
                if let Some(why) = unread {
                    self.say(w, &why);
                }
                w.cancel(run);
                return Verdict::TimedOut;
            }
            w.pause(POLL);
        }
    }

    fn finished(&self, w: &mut dyn TestWorld, run: &EndedRun) -> Verdict {
        let mut logs = String::new();
        let mut broken = Broken::default();
        for job in run.jobs.iter().filter(|job| job.conclusion != "skipped") {
            let log = w.log(&job.id).unwrap_or_else(|why| {
                self.say(w, &format!("no log of {}: {why}", job.name));
                String::new()
            });
            let _ = writeln!(logs, "== {} ==\n{log}", job.name);
            let found = Broken::of(&log);
            if let Some(error) = self.error_of(job, &log, &found) {
                self.say(w, &error);
            }
            broken = broken.merged(found);
        }
        w.keep_logs(&logs);
        self.say_broken(w, &broken);
        if run.conclusion == "success" {
            Verdict::Green
        } else {
            Verdict::Fails
        }
    }

    fn error_of(&self, job: &Job, log: &str, found: &Broken) -> Option<String> {
        let names_tests = !found.names().is_empty();
        let ran_only_tests = matches!(self.asked, Asked::Tests(_));
        if job.conclusion == "success" || (names_tests && ran_only_tests) {
            return None;
        }
        error_beside_tests(&job.steps, log, names_tests)
    }

    fn say_broken(&self, w: &mut dyn TestWorld, broken: &Broken) {
        if broken.names().is_empty() {
            return;
        }
        let word = self.system.word();
        w.say(&format!("{word} tests: {}", broken.line()));
        for (kind, tests) in [("red", &broken.fails), ("hung", &broken.hangs)] {
            for bad in tests {
                w.say(&format!("{word} {kind}: {}: {}", bad.name, bad.error));
            }
        }
    }
}

fn refused_dispatch(why: Error) -> Error {
    if why.to_string().contains("HTTP 422") {
        Error::Failed(
            "GitHub refused the dispatch: rebase onto main first, its rust.yml has no inputs yet"
                .to_string(),
        )
    } else {
        why
    }
}
