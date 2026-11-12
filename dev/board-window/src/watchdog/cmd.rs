// `prw-dev run watch`: the watchdog until Stop (it was `node cli.mjs watch`; control/runners.rs starts it in tmux pr-watch-watchdog).
// The program failing in a look is said once while it is the same, then the watchdog tries again in 2 min, unless Stop came
// meanwhile (loops/cmd.rs's `until_stop`). Node's watchdog ended with exit 1.
use super::world::Real;
use super::{watch, WatchWorld};
use crate::loops::cmd::{until_stop, Words};
use std::path::Path;

const NAP: u64 = 120; // seconds before it tries again

/// Always 0: the watchdog ends at Stop, or its pane starts it again on new code
pub fn main(tools: &Path) -> i32 {
    let rest = |w: &mut Real| {
        w.nap(NAP);
        w.stopped()
    };
    until_stop(|| Real::at(tools), |w| watch(w), |w, line| w.say(line), rest, &Words { failed: "watchdog: it failed in prw-dev", bye: "" })
}
