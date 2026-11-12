// `prw-dev run errors`: the errors loop until Stop (it was `node cli.mjs errors`, with untilstop.ts; run-queue.sh starts it in
// tmux pr-watch-errors). The program failing in it is said once while it is the same, then the loop tries again in 2 min,
// unless Stop came meanwhile. And `prw-dev run errorwatch <verb> ...`: one call of the error watch (watch.rs), for the triage
// session and the devboard's Errors card.
use super::watch::errorwatch;
use super::world::Real;
use super::{errors_loop, ErrorsWorld, NAP};
use crate::loops::cmd::panic_line;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;

/// Always 0: the loop ends at Stop
pub fn loop_main(tools: &Path) -> i32 {
    let mut said = String::new();
    loop {
        let mut w = Real::at(tools);
        let Err(panic) = catch_unwind(AssertUnwindSafe(|| errors_loop(&mut w))) else { return 0 };
        let trouble = format!("the errors loop failed in prw-dev: {}", panic_line(panic.as_ref()));
        if trouble != said {
            w.say(&format!("  {trouble}"));
        }
        said = trouble;
        w.nap(NAP);
        if w.stopped() {
            w.say("stopped by you");
            return 0;
        }
    }
}

/// One call under the lock: what it printed, and what it failed with
fn call(tools: &Path, args: &[String]) -> (Vec<String>, Vec<String>) {
    let mut w = Real::at(tools);
    w.ship.loud = false; // a queue.log line is not printed: `--take` prints JSON alone
    w.locked(|w| errorwatch(w, args));
    (w.out, w.errs)
}

/// `errorwatch <verb> ...`: exit 1 when a line failed, else 0
pub fn main(tools: &Path, args: &[String]) -> i32 {
    let (out, errs) = call(tools, args);
    out.iter().for_each(|line| println!("{line}"));
    errs.iter().for_each(|line| eprintln!("{line}"));
    i32::from(!errs.is_empty())
}

/// The devboard's press (Clear on its Errors card), in the window's own process: what it printed, or what it failed with
pub fn press(tools: &Path, args: &[String]) -> Result<String, String> {
    let (out, errs) = call(tools, args);
    if errs.is_empty() { Ok(out.join("\n")) } else { Err(errs.join("\n")) }
}
