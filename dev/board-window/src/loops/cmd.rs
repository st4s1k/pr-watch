use super::build::ship::BuildShip as _;
use super::build::BuildLoop;
use super::buildworld::{self, PassRef};
use super::passworld::LoopEnd;
use super::tools::ToolsLoop;
use super::toolsworld::Real;
use crate::cmds::devhome::DevHome;
use crate::ship::release::ShipRelease as _;
use crate::ship::world::Real as Ship;
use crate::standing::{self, Stop};
use std::any::Any;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;

const LOOK: u64 = 30;

pub(crate) struct UntilStop<'a> {
    pub failed: &'a str,
    pub bye: &'a str,
}

impl UntilStop<'_> {
    pub fn run<W>(
        &self,
        make: impl Fn() -> W,
        run: impl Fn(&mut W),
        say: impl Fn(&mut W, &str),
        rest: impl Fn(&mut W) -> bool,
    ) -> i32 {
        let mut said = String::new();
        loop {
            let mut w = make();
            let Err(panic) = catch_unwind(AssertUnwindSafe(|| run(&mut w))) else {
                return 0;
            };
            let trouble = format!("{}: {}", self.failed, LoopCmd::panic_line(panic.as_ref()));
            if trouble != said {
                say(&mut w, &trouble);
            }
            said = trouble;
            if rest(&mut w) {
                if !self.bye.is_empty() {
                    say(&mut w, self.bye);
                }
                return 0;
            }
        }
    }
}

pub struct LoopCmd;

impl LoopCmd {
    pub(crate) fn panic_line(panic: &(dyn Any + Send)) -> String {
        let said = panic
            .downcast_ref::<String>()
            .map(String::as_str)
            .or_else(|| panic.downcast_ref::<&str>().copied());
        said.unwrap_or("it gave no words")
            .lines()
            .next()
            .unwrap_or("")
            .chars()
            .take(200)
            .collect()
    }

    pub(crate) fn stopped(tools: &Path) -> bool {
        DevHome::of(tools)
            .join("state")
            .join(crate::control::start::STOPPED)
            .is_file()
    }

    pub(crate) fn nap(tools: &Path, seconds: u64) {
        let mut looks = seconds.div_ceil(LOOK);
        while looks > 0 && !Self::stopped(tools) {
            std::thread::sleep(std::time::Duration::from_secs(LOOK.min(seconds)));
            looks -= 1;
        }
    }

    pub fn exit_of(tools: &Path, run: impl FnOnce() -> LoopEnd, after: impl FnOnce()) -> i32 {
        match catch_unwind(AssertUnwindSafe(run)) {
            Ok(LoopEnd::Stopping) => 1,
            Ok(LoopEnd::Stopped) => 0,
            Err(panic) => {
                after();
                standing::update_current(|s, now| s.set_stop(Stop::Error, now));
                Ship::at(tools, "").say(&format!(
                    "stopping: the loop failed in prw-dev ({})",
                    Self::panic_line(panic.as_ref())
                ));
                1
            }
        }
    }

    pub fn main(tools: &Path) -> i32 {
        std::env::set_var("LANE", "tools");
        Self::exit_of(tools, || ToolsLoop::run(&mut Real::at(tools)), || {})
    }

    pub fn loop_main(tools: &Path) -> i32 {
        if std::env::var("LANE").is_ok_and(|lane| lane == "tools") {
            return Self::main(tools);
        }
        let first = std::env::var("FIRST").unwrap_or_default();
        let world = buildworld::Real::at(tools);
        Self::exit_of(
            tools,
            || {
                let mut pass = PassRef(&world.pass);
                BuildLoop::new(&mut pass, &world, &world, &world, &world, &world).run(&first)
            },
            || drop(world.shipped()),
        )
    }
}

#[cfg(test)]
#[path = "tests/cmd.rs"]
mod tests;
