use crate::Error;
use std::path::PathBuf;
use std::process::Command;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

pub type Cmd = Vec<Vec<String>>;

pub fn cmd(words: &[&str]) -> Cmd {
    vec![words.iter().map(std::string::ToString::to_string).collect()]
}

pub fn run_steps(runner: &dyn Runner, steps: &[Vec<String>]) -> Result<String, Error> {
    steps.iter().try_fold(String::new(), |_, args| {
        let cmd = args.first().map_or("", String::as_str);
        let span = tracing::info_span!("board:action", cmd, result = tracing::field::Empty);
        let _entered = span.enter();
        let out = runner.run(args);
        span.record("result", if out.is_ok() { "ok" } else { "err" });
        out
    })
}

pub fn now_iso() -> String {
    let out = Command::new("date").arg("+%Y-%m-%dT%H:%M:%S").output();
    out.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default()
}

pub trait Runner: Send + Sync {
    fn run(&self, args: &[String]) -> Result<String, Error>;
}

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

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Then {
    Nothing,
    Restart,
}

pub struct Done {
    pub what: String,
    pub then: Then,
    pub answer: Result<String, Error>,
}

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

#[derive(Clone)]
pub struct Recorder {
    calls: Arc<Mutex<Vec<Vec<String>>>>,
    answer: Arc<Mutex<Result<String, String>>>,
    slow: Arc<Mutex<Duration>>,
    held: Arc<(Mutex<bool>, Condvar)>,
}

pub struct Hold(Arc<(Mutex<bool>, Condvar)>);

impl Drop for Hold {
    fn drop(&mut self) {
        let (lock, wake) = &*self.0;
        *lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = false;
        wake.notify_all();
    }
}

impl Recorder {
    pub fn new() -> Self {
        Recorder {
            calls: Arc::default(),
            answer: Arc::new(Mutex::new(Ok(String::new()))),
            slow: Arc::default(),
            held: Arc::new((Mutex::new(false), Condvar::new())),
        }
    }

    pub fn hold(&self) -> Hold {
        *self
            .held
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = true;
        Hold(Arc::clone(&self.held))
    }

    pub fn answers(&self, answer: Result<&str, &str>) {
        *self
            .answer
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) =
            answer.map(String::from).map_err(String::from);
    }

    pub fn takes(&self, time: Duration) {
        *self
            .slow
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = time;
    }

    pub fn calls(&self) -> Vec<String> {
        let all = self
            .calls
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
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
        self.calls
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(args.to_vec());
        let mut held = self
            .held
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        while *held {
            held = self
                .held
                .1
                .wait(held)
                .unwrap_or_else(std::sync::PoisonError::into_inner);
        }
        drop(held);
        std::thread::sleep(
            *self
                .slow
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner),
        );
        self.answer
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
            .map_err(Error::Failed)
    }
}
