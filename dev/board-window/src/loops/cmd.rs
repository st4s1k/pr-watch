// `prw-dev run loop`: the loop of LANE's runner until its stop (it was `node cli.mjs loop`, with untilstop.ts's loopExit;
// control/runners.rs starts it in the runner's tmux session): the feature, bug, tests or Refactor runner's
// build loop (build.rs; FIRST: a built commit shipped first), or the tools runner's (tools.rs, also `prw-dev run tools-loop`).
// And `UntilStop`, the one loop until Stop of the tests job, the errors loop and the watchdog.
use super::build::{BuildLoop, BuildWorld};
use super::buildworld;
use super::passworld::LoopEnd;
use super::tools::ToolsLoop;
use super::toolsworld::Real;
use crate::cmds::devhome::DevHome;
use crate::ship::world::Real as Ship;
use crate::ship::World as _;
use std::any::Any;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;

const LOOK: u64 = 30; // seconds a nap sleeps at a time: Stop ends it within that

/// What a loop that runs until Stop says: `failed` before the panic's line ("  the tests job failed in prw-dev"), and `bye` when
/// Stop came while it waited to try again ("": nothing)
pub(crate) struct UntilStop<'a> {
    pub failed: &'a str,
    pub bye: &'a str,
}

impl UntilStop<'_> {
    /// One loop until Stop: `run` on a fresh world from `make`. The program failing in it is said once while it is the same, then
    /// `rest` (a nap of 2 min; true: Stop came meanwhile) and the loop runs again. Always 0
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

/// The loop commands: the exit status of a loop, a panic in one line, the devboard's Stop and a nap it ends
pub struct LoopCmd;

impl LoopCmd {
    /// A panic in one line, as queue.log says it: its first line, 200 characters at most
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

    /// The devboard's Stop is on (state/STOPPED)
    pub(crate) fn stopped(tools: &Path) -> bool {
        DevHome::of(&tools)
            .join("state")
            .join(crate::control::start::STOPPED)
            .is_file()
    }

    /// A loop's nap, which Stop ends early: 30 s at a time (a shorter nap, as long as it is)
    pub(crate) fn nap(tools: &Path, seconds: u64) {
        let mut looks = seconds.div_ceil(LOOK);
        while looks > 0 && !Self::stopped(tools) {
            std::thread::sleep(std::time::Duration::from_secs(LOOK.min(seconds)));
            looks -= 1;
        }
    }

    /// A loop's exit status: 0 when it stopped, 1 when stopping (said why). The program failing in it is stopping too, said, so a
    /// half-built item never builds twice: the watchdog's doctor looks. `after`: run first after a panic
    pub fn exit_of(tools: &Path, run: impl FnOnce() -> LoopEnd, after: impl FnOnce()) -> i32 {
        match catch_unwind(AssertUnwindSafe(run)) {
            Ok(LoopEnd::Stopping) => 1,
            Ok(LoopEnd::Stopped) => 0,
            Err(panic) => {
                after();
                Ship::at(tools, "").say(&format!(
                    "stopping: the loop failed in prw-dev ({})",
                    Self::panic_line(panic.as_ref())
                ));
                1
            }
        }
    }

    /// The tools runner's loop, whatever started it
    pub fn main(tools: &Path) -> i32 {
        std::env::set_var("LANE", "tools");
        Self::exit_of(tools, || ToolsLoop::run(&mut Real::at(tools)), || {})
    }

    /// The loop of LANE's runner. A build loop that failed waits for the item being shipped before it says so
    pub fn loop_main(tools: &Path) -> i32 {
        if std::env::var("LANE").is_ok_and(|lane| lane == "tools") {
            return Self::main(tools);
        }
        let first = std::env::var("FIRST").unwrap_or_default();
        let world = std::cell::RefCell::new(buildworld::Real::at(tools));
        Self::exit_of(
            tools,
            || BuildLoop::run(&mut *world.borrow_mut(), &first),
            || drop(world.try_borrow_mut().map(|mut world| world.shipped())),
        )
    }
}

#[cfg(test)]
#[path = "tests/cmd.rs"]
mod tests;
