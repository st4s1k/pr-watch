use super::logs::LogDay;
use super::originlock::Origin;
use super::runners::HEALTH;
use super::worker::LaneWorker;
use super::{RealTmux, Tmux, World};
use crate::cmds::files;
use crate::cmds::optimizer;
use crate::loops::pass::Pass;
use crate::loops::passworld::NEW_CODE;
use crate::program::Program;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

const EVERY: Duration = Duration::from_secs(30);

pub(crate) struct HealthLoop<'a> {
    pub(crate) tools: &'a Path,
}

impl HealthLoop<'_> {
    pub(crate) fn command(&self) -> Command {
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

    fn pass(&self) {
        self.check();
        Origin::real(self.tools).keep_lock(
            RealTmux
                .list()
                .iter()
                .any(|name| LaneWorker::of_tmux(name).is_some()),
        );
        let rotated = LogDay {
            tools: self.tools,
            now: &jiff::Zoned::now(),
        }
        .rotate();
        match rotated {
            Ok(Some(day)) => optimizer::run_rotation(self.tools, &day, &RealTmux),
            Ok(None) => {}
            Err(why) => files::say(self.tools, &format!("logs: the daily step failed: {why}")),
        }
    }

    fn run(&self) -> i32 {
        let code = Pass::own_code();
        loop {
            self.pass();
            std::thread::sleep(EVERY);
            if Pass::own_code() != code {
                files::say(self.tools, &format!("health: {NEW_CODE}"));
                World::ask_restart(self.tools, &[HEALTH]);
                return 0;
            }
        }
    }
}

pub fn main(tools: &Path) -> i32 {
    HealthLoop { tools }.run()
}

#[cfg(test)]
#[path = "tests/healthloop.rs"]
mod tests;
