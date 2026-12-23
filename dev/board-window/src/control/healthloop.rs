use super::agyconversations::AgyConversations;
use super::logs::LogDay;
use super::originlock::Origin;
use super::runners::HEALTH;
use super::worker::LaneWorker;
use super::{HostSessions, SessionHost, World};
use crate::cmds::devhome::DevHome;
use crate::cmds::files;
use crate::cmds::optimizer;
use crate::loops::pass::Pass;
use crate::loops::passworld::NEW_CODE;
use crate::program::Program;
use crate::standing::{self, Stage, Standing, Stop};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

const EVERY: Duration = Duration::from_secs(30);

#[derive(Default)]
pub struct FailureLog {
    last: Option<String>,
}

impl FailureLog {
    pub fn on_pass(&mut self, failure: Option<String>, recovered: Option<&str>) -> Option<String> {
        if let Some(line) = failure {
            if self.last.as_deref() == Some(line.as_str()) {
                None
            } else {
                self.last = Some(line.clone());
                Some(line)
            }
        } else {
            self.last.take()?;
            recovered.map(str::to_string)
        }
    }
}

pub struct HealthLoop<'a> {
    tools: &'a Path,
    list_log: FailureLog,
    daily_log: FailureLog,
}

impl HealthLoop<'_> {
    fn command(&self) -> Command {
        let mut check = Program::part(self.tools);
        check.arg("health-check");
        check
    }

    fn check(&self) {
        let _ = self
            .command()
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .status();
    }

    pub fn lanes_run(listed: Result<Vec<String>, crate::Error>) -> Option<bool> {
        let names = listed.ok()?;
        Some(names.iter().any(|name| LaneWorker::of_tmux(name).is_some()))
    }

    fn pass(&mut self) {
        self.check();
        let host = HostSessions::for_tools(self.tools);
        let listed = host.listed();
        let list_failure = listed.as_ref().err().map(|why| {
            format!("health: could not list the sessions ({why}): the origin lock stays")
        });
        if let Some(line) = self
            .list_log
            .on_pass(list_failure, Some("health: the sessions are listed again"))
        {
            files::say(self.tools, &line);
        }
        if let Some(run) = Self::lanes_run(listed) {
            Origin::real(self.tools).keep_lock(run);
        }
        let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
        let rotated = LogDay {
            tools: self.tools,
            now: &jiff::Zoned::now(),
            agy: &AgyConversations::of_home(&home),
        }
        .rotate();
        let daily_failure = match rotated {
            Ok(Some(day)) => {
                optimizer::run_rotation(self.tools, &day, &host);
                None
            }
            Ok(None) => None,
            Err(why) => Some(format!("logs: the daily step failed: {why}")),
        };
        if let Some(line) = self.daily_log.on_pass(daily_failure, None) {
            files::say(self.tools, &line);
        }
    }

    fn run(&mut self) -> i32 {
        let standing_path = DevHome::of(self.tools)
            .join("state")
            .join(Standing::worker_file("health"));
        let _ = Standing::new("health", "health", Stage::Idle, standing::now_seconds())
            .write(&standing_path);
        let _guard = standing::scope(standing_path.clone(), false);
        standing::set_process_env(&standing_path);
        let code = Pass::own_code();
        loop {
            standing::update_current(|s, now| s.set_stage(Stage::HealthCheck, "", now));
            self.pass();
            standing::update_current(|s, now| s.set_stage(Stage::Idle, "", now));
            std::thread::sleep(EVERY);
            if Pass::own_code() != code {
                standing::update_current(|s, now| s.set_stop(Stop::Restart, now));
                files::say(self.tools, &format!("health: {NEW_CODE}"));
                World::ask_restart(self.tools, &[HEALTH]);
                return 0;
            }
        }
    }
}

pub fn main(tools: &Path) -> i32 {
    HealthLoop {
        tools,
        list_log: FailureLog::default(),
        daily_log: FailureLog::default(),
    }
    .run()
}
