// `prw-dev run tests`: the tests job until Stop (it was `node cli.mjs tests`, with untilstop.ts; control/runners.rs starts it in tmux
// pr-watch-tests). The program failing in it is said once while it is the same, then the job tries again in 2 min, unless Stop
// came meanwhile (loops/cmd.rs's `until_stop`).
use super::world::Real;
use super::{tests_job, JobWorld, TestsWorld, NAP};
use crate::loops::cmd::{until_stop, Words};
use std::path::Path;

/// Always 0: the job ends at Stop, or its pane starts it again on new code
pub fn main(tools: &Path) -> i32 {
    let rest = |w: &mut Real| {
        w.nap(NAP);
        w.stopped()
    };
    until_stop(|| Real::at(tools), |w| tests_job(w), |w, line| w.say(line), rest, &Words { failed: "  the tests job failed in prw-dev", bye: "tests: stopped by you" })
}
