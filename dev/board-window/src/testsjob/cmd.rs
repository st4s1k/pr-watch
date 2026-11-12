// `prw-dev run tests`: the tests job until Stop (it was `node cli.mjs tests`, with untilstop.ts; run-queue.sh starts it in tmux
// pr-watch-tests). The program failing in it is said once while it is the same, then the job tries again in 2 min, unless Stop
// came meanwhile.
use super::world::Real;
use super::{tests_job, JobWorld, TestsWorld, NAP};
use crate::loops::cmd::panic_line;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;

/// Always 0: the job ends at Stop, or its pane starts it again on new code
pub fn main(tools: &Path) -> i32 {
    let mut said = String::new();
    loop {
        let mut w = Real::at(tools);
        let Err(panic) = catch_unwind(AssertUnwindSafe(|| tests_job(&mut w))) else { return 0 };
        let trouble = format!("the tests job failed in prw-dev: {}", panic_line(panic.as_ref()));
        if trouble != said {
            w.say(&format!("  {trouble}"));
        }
        said = trouble;
        w.nap(NAP);
        if w.stopped() {
            w.say("tests: stopped by you");
            return 0;
        }
    }
}
