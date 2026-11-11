// The health loop (`prw-dev run health-loop`, tmux session pr-watch-health): every 30 s the health check (the tool health-check writes
// state/health.json: the runners and the dev board read it), the lock on origin renewed while a runner runs and let go once none does
// (originlock.rs), and the logs' daily step (logs.rs; a failure is one queue.log line, never the loop's end). The check runs as a node
// of its own, "cli.mjs health-check", which the board's Watch finds (devboard/hooks/reader/lanehang.ts).
use super::originlock::{keep_lock, Origin};
use super::runners::runners;
use super::{logs, RealTmux, Tmux};
use crate::cmds::files;
use crate::node;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

const EVERY: Duration = Duration::from_secs(30);

/// The health check, run as node's `cli.mjs health-check`: its output dropped, its errors shown
fn check(tools: &Path) {
    let node = node::find().unwrap_or_else(|| "node".into());
    let _ = Command::new(node).arg("--no-warnings").arg(tools.join("runner/ts/cli.mjs")).arg("health-check")
        .stdin(Stdio::null()).stdout(Stdio::null()).status();
}

/// One pass: the check, the lock, the logs
fn pass(tools: &Path) {
    check(tools);
    keep_lock(&Origin::real(tools), runners().iter().any(|(session, _)| RealTmux.has(session)));
    if let Err(why) = logs::rotate(tools, &jiff::Zoned::now()) {
        files::say(tools, &format!("logs: the daily step failed: {why}"));
    }
}

/// The loop: it never ends (Stop ends its tmux session)
pub fn main(tools: &Path) -> i32 {
    loop {
        pass(tools);
        std::thread::sleep(EVERY);
    }
}
