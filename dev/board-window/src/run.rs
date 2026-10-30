// What a press runs: `bash <tools>/run-queue.sh <args>` (PRW_BY=board, so queue.log says a press from the board), on a
// thread of its own so the window never waits. The window never writes a file itself (the item, 2026-10-29). A press
// that fails comes back as a line in Notifications. Tests use the Recorder in place of the shell.
use serde_json::Value;
use std::path::PathBuf;
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// What a press runs: run-queue.sh calls one after the other (each the words after run-queue.sh), stopped at the first
/// that fails; none: the press only changes the view. A call of the one word ELSE parts them: the calls after it run only
/// when the ones before it failed
pub type Cmd = Vec<Vec<String>>;

/// The call that parts a command's first way from its second (`or_else`)
const ELSE: &str = "||";

/// A command of one call, from its words
pub fn cmd(words: &[&str]) -> Cmd {
    vec![words.iter().map(|w| w.to_string()).collect()]
}

/// The command `first`, and when it fails the call `words` instead (a park: the inbox's item first, else the queue's)
pub fn or_else(mut first: Cmd, words: &[&str]) -> Cmd {
    first.push(vec![ELSE.to_string()]);
    first.extend(cmd(words));
    first
}

/// Runs a command's calls with `runner`: its last answer, or the first failure; after ELSE the calls run only if the
/// ones before failed
pub fn run_steps(runner: &dyn Runner, steps: &[Vec<String>]) -> Result<String, String> {
    let at = steps.iter().position(|s| s.first().map(String::as_str) == Some(ELSE));
    let (way, other) = match at {
        Some(i) => (&steps[..i], &steps[i + 1..]),
        None => (steps, &steps[..0]),
    };
    let first = way.iter().try_fold(String::new(), |_, args| runner.run(args));
    if first.is_ok() || other.is_empty() {
        return first;
    }
    other.iter().try_fold(String::new(), |_, args| runner.run(args))
}

/// This Mac's time now as the runner writes it ("2026-10-29T10:41:07"), from `date`
pub fn now_iso() -> String {
    let out = Command::new("date").arg("+%Y-%m-%dT%H:%M:%S").output();
    out.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default()
}

/// Runs one run-queue.sh command: what it printed, or why it failed
pub trait Runner: Send + Sync {
    fn run(&self, args: &[String]) -> Result<String, String>;
}

/// The real one: run-queue.sh in the tools folder
pub struct Shell {
    pub tools: PathBuf,
}

impl Runner for Shell {
    fn run(&self, args: &[String]) -> Result<String, String> {
        let out = Command::new("bash")
            .arg(self.tools.join("run-queue.sh"))
            .args(args)
            .current_dir(&self.tools)
            .env("PRW_BY", "board")
            .output()
            .map_err(|e| e.to_string())?;
        let said = |bytes: &[u8]| String::from_utf8_lossy(bytes).trim().to_string();
        if out.status.success() {
            return Ok(said(&out.stdout));
        }
        let why = [said(&out.stderr), said(&out.stdout)]
            .into_iter()
            .find(|s| !s.is_empty())
            .unwrap_or_else(|| format!("exit {}", out.status.code().unwrap_or(1)));
        Err(why)
    }
}

/// What to do with a command's answer, besides showing a failure
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Then {
    Nothing,
    /// The answer is a suite log (`progress --suite`), shown under the tests card
    Suite,
    /// The window's own restart: an OK answer closes it
    Restart,
}

/// A command that ended: what it was called, and its answer
pub struct Done {
    pub what: String,
    pub then: Then,
    pub answer: Result<String, String>,
}

/// The last line of a failure, at most 140 characters, as the terminal board said it (parkio.ts failureLine)
pub fn failure_line(why: &str) -> String {
    let last = why
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .next_back()
        .unwrap_or("");
    if last.chars().count() > 140 {
        let cut: String = last.chars().take(139).collect();
        format!("{cut}…")
    } else {
        last.to_string()
    }
}

/// The suite log's lines (the failed ones first, then the log) from `progress --suite`'s JSON; the reason when the log is
/// missing
pub fn suite_lines(answer: &str) -> Vec<String> {
    let Ok(v) = serde_json::from_str::<Value>(answer) else {
        return vec!["The suite log could not be read.".into()];
    };
    if let Some(missing) = v["missing"].as_str() {
        return vec![missing.into()];
    }
    let lines = |k: &str| -> Vec<String> {
        v[k].as_array()
            .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
            .unwrap_or_default()
    };
    [lines("failed"), lines("log")].concat()
}

/// A stand-in for tests: records every call, answers with what it was told, or fails with the reason it was given
#[derive(Clone)]
pub struct Recorder {
    calls: Arc<Mutex<Vec<Vec<String>>>>,
    answer: Arc<Mutex<Result<String, String>>>,
    refused: Arc<Mutex<Option<String>>>,
    slow: Arc<Mutex<Duration>>,
}

impl Recorder {
    pub fn new() -> Self {
        Recorder {
            calls: Arc::default(),
            answer: Arc::new(Mutex::new(Ok(String::new()))),
            refused: Arc::default(),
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

    /// A call with this word in it fails (the others answer as told)
    pub fn refuses(&self, word: &str) {
        *self.refused.lock().unwrap() = Some(word.to_string());
    }

    /// The calls so far, each as its words joined by a space
    pub fn calls(&self) -> Vec<String> {
        let all = self.calls.lock().unwrap();
        all.iter().map(|c| c.join(" ")).collect()
    }
}

impl Runner for Recorder {
    fn run(&self, args: &[String]) -> Result<String, String> {
        self.calls.lock().unwrap().push(args.to_vec());
        std::thread::sleep(*self.slow.lock().unwrap());
        if let Some(word) = self.refused.lock().unwrap().as_ref() {
            if args.contains(word) {
                return Err(format!("{word} refused"));
            }
        }
        self.answer.lock().unwrap().clone()
    }
}
