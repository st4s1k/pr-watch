// The health loop (`prw-dev run health-loop`, tmux session pr-watch-health): every 30 s the health check (the tool health-check writes
// state/health.json: the runners and the dev board read it), the lock on origin renewed while a runner runs and let go once none does
// (originlock.rs), and the logs' daily step (logs.rs; a failure is one queue.log line, never the loop's end). The check runs as a process
// of its own, `prw-dev run health-check`, which the watchdog finds (watchdog/look.rs).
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

/// The loop of one tools folder
pub(crate) struct HealthLoop<'a> {
    pub(crate) tools: &'a Path,
}

impl HealthLoop<'_> {
    /// The health check as a process of its own: `prw-dev run health-check`
    pub(crate) fn command(&self) -> Command {
        let mut check = Program::part(self.tools);
        check.arg("health-check");
        check
    }

    /// The health check, run: its output dropped, its errors shown
    fn check(&self) {
        let _ = self
            .command()
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .status();
    }

    /// One pass: the check, the lock, the logs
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

    /// The loop: it never ends (Stop ends its tmux session)
    fn run(&self) -> i32 {
        loop {
            self.pass();
            std::thread::sleep(EVERY);
        }
    }
}

/// The loop: it never ends (Stop ends its tmux session)
pub fn main(tools: &Path) -> i32 {
    HealthLoop { tools }.run()
}

#[cfg(test)]
#[path = "tests/healthloop.rs"]
mod tests;
