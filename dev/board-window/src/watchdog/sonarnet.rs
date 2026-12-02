use crate::cmds::devhome::DevHome;
use crate::cmds::sonar::{self, Real};
use crate::control::holds::Holds;
use crate::reader::doctors::LANES;
use crate::ship::world::Real as Ship;
use crate::testsjob::state::JobFile;
use crate::Error;
use serde_json::Value;
use std::path::PathBuf;
use std::process::{Command, Stdio};

pub const IDLE: i64 = 3600;
const SCANS: &str = r"prw-dev run sonar-(rescan|check)( |$)";

pub trait SonarIdle {
    fn now(&mut self) -> i64;
    fn since(&mut self) -> Option<i64>;
    fn used_at(&mut self) -> Option<i64>;
    fn scanning(&mut self) -> bool;
    fn holds(&mut self) -> Holds;
    fn stopped(&mut self) -> bool;
    fn idle(&mut self, mark: &str) -> bool;
    fn tests_running(&mut self) -> bool;
    fn stop(&mut self) -> Result<(), Error>;
    fn card(&mut self, text: &str);
    fn clock(&mut self) -> String;
    fn say(&mut self, line: &str);
}

pub struct SonarNet;

impl SonarNet {
    pub fn run(w: &mut dyn SonarIdle) {
        let Some(since) = w.since() else { return };
        let used = w.used_at().unwrap_or(since);
        if w.now() - used < IDLE || w.scanning() || w.tests_running() {
            return;
        }
        let holds = w.holds();
        let stopped = w.stopped();
        for l in LANES.iter().take(5) {
            let held = holds.held(stopped, l.0).held != "running";
            if !held && !w.idle(l.1) {
                return;
            }
        }
        match w.stop() {
            Ok(()) => {
                w.say("sonar: stopped idle");
                let at = w.clock();
                w.card(&format!("stopped idle at {at}"));
            }
            Err(why) => w.say(&format!("sonar: the idle stop failed: {why}")),
        }
    }
}

pub struct RealSonar {
    state: PathBuf,
    tools: PathBuf,
}

impl RealSonar {
    pub fn at(tools: &std::path::Path) -> RealSonar {
        RealSonar {
            state: DevHome::of(tools).join("state"),
            tools: tools.to_path_buf(),
        }
    }
}

impl SonarIdle for RealSonar {
    fn now(&mut self) -> i64 {
        jiff::Timestamp::now().as_second()
    }
    fn since(&mut self) -> Option<i64> {
        Real::since()
    }
    fn used_at(&mut self) -> Option<i64> {
        std::fs::read_to_string(self.state.join(sonar::USED))
            .ok()?
            .trim()
            .parse()
            .ok()
    }
    fn scanning(&mut self) -> bool {
        Command::new("pgrep")
            .args(["-f", SCANS])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    }
    fn holds(&mut self) -> Holds {
        Holds::read(&self.state)
    }
    fn stopped(&mut self) -> bool {
        self.state.join("STOPPED").exists()
    }
    fn idle(&mut self, mark: &str) -> bool {
        self.state.join(format!(".{mark}-idle")).exists()
    }
    fn tests_running(&mut self) -> bool {
        std::fs::read_to_string(self.state.join("tests-job.json"))
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
            .and_then(|j| j.get("state")?.as_str().map(|s| s == "running"))
            .unwrap_or(false)
    }
    fn stop(&mut self) -> Result<(), Error> {
        Real::stop()
    }
    fn card(&mut self, text: &str) {
        JobFile {
            path: &self.state.join("tests-job.json"),
        }
        .sonar_line(text);
    }
    fn clock(&mut self) -> String {
        jiff::Zoned::now().strftime("%H:%M").to_string()
    }
    fn say(&mut self, line: &str) {
        Ship::line_out(&self.tools, "", line, true);
    }
}

#[cfg(test)]
#[path = "tests/sonarnet.rs"]
mod tests;
