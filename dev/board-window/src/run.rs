// What a press runs, on a thread of its own so the window never waits: one of the commands moved into Rust (cmds/) runs
// in this process; any other is the program's own part, `prw-dev run <args>` (PRW_BY=board, so queue.log says a press from the
// board). A press that fails comes back as a line in Notifications. Tests use the Recorder in place of the shell.
use crate::Error;
use std::path::PathBuf;
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// What a press runs: commands one after the other (each the words after `prw-dev run`), stopped at the first
/// that fails; none: the press only changes the view
pub type Cmd = Vec<Vec<String>>;

/// A command of one call, from its words
pub fn cmd(words: &[&str]) -> Cmd {
    vec![words.iter().map(|w| w.to_string()).collect()]
}

/// Runs a command's calls with `runner`: its last answer, or the first failure
pub fn run_steps(runner: &dyn Runner, steps: &[Vec<String>]) -> Result<String, Error> {
    steps
        .iter()
        .try_fold(String::new(), |_, args| runner.run(args))
}

/// This Mac's time now as the runner writes it ("2026-10-29T10:41:07"), from `date`
pub fn now_iso() -> String {
    let out = Command::new("date").arg("+%Y-%m-%dT%H:%M:%S").output();
    out.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default()
}

/// Runs one command (the words after `prw-dev run`): what it printed, or why it failed
pub trait Runner: Send + Sync {
    fn run(&self, args: &[String]) -> Result<String, Error>;
}

/// The real one: a moved command in this process, else the program's own part in the tools folder
pub struct Shell {
    pub tools: PathBuf,
}

impl Runner for Shell {
    fn run(&self, args: &[String]) -> Result<String, Error> {
        if let Some(answer) = crate::cmds::run(&self.tools, args, true) {
            return answer;
        }
        let out = crate::program::Program::part(&self.tools)
            .args(args)
            .current_dir(&self.tools)
            .env("PRW_BY", "board")
            .output()?;
        let said = |bytes: &[u8]| String::from_utf8_lossy(bytes).trim().to_string();
        if out.status.success() {
            return Ok(said(&out.stdout));
        }
        let why = [said(&out.stderr), said(&out.stdout)]
            .into_iter()
            .find(|s| !s.is_empty())
            .unwrap_or_else(|| format!("exit {}", out.status.code().unwrap_or(1)));
        Err(Error::Failed(why))
    }
}

/// What to do with a command's answer, besides showing a failure
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Then {
    Nothing,
    /// The window's own restart: an OK answer closes it
    Restart,
}

/// A command that ended: what it was called, and its answer
pub struct Done {
    pub what: String,
    pub then: Then,
    pub answer: Result<String, Error>,
}

/// The last line of a failure, at most 140 characters, as the terminal board said it (parkio.ts failureLine)
pub fn failure_line(why: &str) -> String {
    let last = why
        .lines()
        .map(str::trim)
        .rfind(|l| !l.is_empty())
        .unwrap_or("");
    if last.chars().count() > 140 {
        let cut: String = last.chars().take(139).collect();
        format!("{cut}…")
    } else {
        last.to_string()
    }
}

/// A stand-in for tests: records every call, answers with what it was told, or fails with the reason it was given
#[derive(Clone)]
pub struct Recorder {
    calls: Arc<Mutex<Vec<Vec<String>>>>,
    answer: Arc<Mutex<Result<String, String>>>,
    slow: Arc<Mutex<Duration>>,
}

impl Recorder {
    pub fn new() -> Self {
        Recorder {
            calls: Arc::default(),
            answer: Arc::new(Mutex::new(Ok(String::new()))),
            slow: Arc::default(),
        }
    }

    /// What every call answers from now on
    pub fn answers(&self, answer: Result<&str, &str>) {
        *self.answer.lock().unwrap() = answer.map(String::from).map_err(String::from);
    }

    /// Every call takes this long to answer
    pub fn takes(&self, time: Duration) {
        *self.slow.lock().unwrap() = time;
    }

    /// The calls so far, each as its words joined by a space
    pub fn calls(&self) -> Vec<String> {
        let all = self.calls.lock().unwrap();
        all.iter().map(|c| c.join(" ")).collect()
    }
}

impl Default for Recorder {
    fn default() -> Self {
        Self::new()
    }
}

impl Runner for Recorder {
    fn run(&self, args: &[String]) -> Result<String, Error> {
        self.calls.lock().unwrap().push(args.to_vec());
        std::thread::sleep(*self.slow.lock().unwrap());
        self.answer.lock().unwrap().clone().map_err(Error::Failed)
    }
}
