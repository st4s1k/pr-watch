// `prw-dev run tools-loop`: the tools runner's loop until its stop (it was `LANE=tools node cli.mjs loop`, with untilstop.ts's
// loopExit; runner/tools-runner.sh starts it in tmux pr-watch-tools-runner).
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

/// Exit 0 when it stopped, 1 when stopping (said why). The program failing in it is stopping too, said, so a half-built item
/// never builds twice: the watchdog's doctor looks. The runner is the tools runner, whatever started it
pub fn main(tools: &Path) -> i32 {
    std::env::set_var("LANE", "tools");
    match catch_unwind(AssertUnwindSafe(|| tools_loop(&mut Real::at(tools)))) {
        Ok(LoopEnd::Stopping) => 1,
        Ok(_) => 0,
        Err(panic) => {
            Ship::at(tools, "").say(&format!("stopping: the loop failed in prw-dev ({})", panic_line(panic.as_ref())));
            1
        }
    }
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
