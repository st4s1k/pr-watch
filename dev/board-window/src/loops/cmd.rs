// `prw-dev run loop`: the loop of LANE's runner until its stop (it was `node cli.mjs loop`, with untilstop.ts's loopExit;
// run-queue.sh and runner/tools-runner.sh start it in the runner's tmux session): the feature, bug, tests or Refactor runner's
// build loop (build.rs; FIRST: a built commit shipped first), or the tools runner's (tools.rs, also `prw-dev run tools-loop`).
use super::build::{build_loop, BuildWorld};
use super::buildworld;
use super::pass::LoopEnd;
use super::tools::tools_loop;
use super::toolsworld::Real;
use crate::ship::world::Real as Ship;
use crate::ship::World as _;
use std::any::Any;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;

/// A panic in one line, as queue.log says it: its first line, 200 characters at most
pub(super) fn panic_line(panic: &(dyn Any + Send)) -> String {
    let said = panic.downcast_ref::<String>().map(String::as_str).or_else(|| panic.downcast_ref::<&str>().copied());
    said.unwrap_or("it gave no words").lines().next().unwrap_or("").chars().take(200).collect()
}

/// A loop's exit status: 0 when it stopped, 1 when stopping (said why). The program failing in it is stopping too, said, so a
/// half-built item never builds twice: the watchdog's doctor looks. `after`: run first after a panic
pub fn exit_of(tools: &Path, run: impl FnOnce() -> LoopEnd, after: impl FnOnce()) -> i32 {
    match catch_unwind(AssertUnwindSafe(run)) {
        Ok(LoopEnd::Stopping) => 1,
        Ok(LoopEnd::Stopped) => 0,
        Err(panic) => {
            after();
            Ship::at(tools, "").say(&format!("stopping: the loop failed in prw-dev ({})", panic_line(panic.as_ref())));
            1
        }
    }
}

/// The tools runner's loop, whatever started it
pub fn main(tools: &Path) -> i32 {
    std::env::set_var("LANE", "tools");
    exit_of(tools, || tools_loop(&mut Real::at(tools)), || {})
}

/// The loop of LANE's runner. A build loop that failed waits for the item being shipped before it says so
pub fn loop_main(tools: &Path) -> i32 {
    if std::env::var("LANE").is_ok_and(|lane| lane == "tools") {
        return main(tools);
    }
    let first = std::env::var("FIRST").unwrap_or_default();
    let world = std::cell::RefCell::new(buildworld::Real::at(tools));
    exit_of(tools, || build_loop(&mut *world.borrow_mut(), &first), || drop(world.try_borrow_mut().map(|mut world| world.shipped())))
}

#[cfg(test)]
mod tests {
    use super::panic_line;
    use std::panic::catch_unwind;

    #[test]
    fn a_panic_is_said_in_one_line() {
        let long = catch_unwind(|| panic!("{}\nmore", "x".repeat(300))).unwrap_err();
        assert_eq!(panic_line(long.as_ref()), "x".repeat(200));
        let plain = catch_unwind(|| panic!("no worktree")).unwrap_err();
        assert_eq!(panic_line(plain.as_ref()), "no worktree");
    }
}
