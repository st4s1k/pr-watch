// `prw-dev run errors`: the errors loop until Stop (it was `node cli.mjs errors`, with untilstop.ts; control/runners.rs starts it in
// tmux pr-watch-errors). The program failing in it is said once while it is the same, then the loop tries again in 2 min,
// unless Stop came meanwhile (loops/cmd.rs's `until_stop`). And `prw-dev run errorwatch <verb> ...`: one call of the error watch (watch.rs), for the triage
// session and the devboard's Errors card.
use super::watch::errorwatch;
use super::world::Real;
use super::{errors_loop, ErrorsWorld, NAP};
use crate::loops::cmd::{until_stop, Words};
use crate::Error;
use std::path::Path;

/// Always 0: the loop ends at Stop
pub fn loop_main(tools: &Path) -> i32 {
    let rest = |w: &mut Real| {
        w.nap(NAP);
        w.stopped()
    };
    until_stop(|| Real::at(tools), |w| errors_loop(w), |w, line| w.say(line), rest, &Words { failed: "  the errors loop failed in prw-dev", bye: "stopped by you" })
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
pub fn press(tools: &Path, args: &[String]) -> Result<String, Error> {
    let (out, errs) = call(tools, args);
    if errs.is_empty() { Ok(out.join("\n")) } else { Err(Error::Failed(errs.join("\n"))) }
}
