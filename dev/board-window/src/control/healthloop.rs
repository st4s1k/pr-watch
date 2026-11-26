use super::builder::LaneBuilder;
use super::logs::LogDay;
use super::originlock::Origin;
use super::{RealTmux, Tmux};
use crate::cmds::files;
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
                .any(|name| LaneBuilder::of_tmux(name).is_some()),
        );
        if let Err(why) = (LogDay {
            tools: self.tools,
            now: &jiff::Zoned::now(),
        })
        .rotate()
        {
            files::say(self.tools, &format!("logs: the daily step failed: {why}"));
        }
    }

    fn run(&self) -> i32 {
        loop {
            self.pass();
            std::thread::sleep(EVERY);
        }
    }
}

pub fn main(tools: &Path) -> i32 {
    HealthLoop { tools }.run()
}

#[cfg(test)]
#[path = "tests/healthloop.rs"]
mod tests;
