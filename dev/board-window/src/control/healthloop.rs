// The health loop (`prw-dev run health-loop`, tmux session pr-watch-health): every 30 s the health check (the tool health-check writes
// state/health.json: the runners and the dev board read it), the lock on origin renewed while a runner runs and let go once none does
// (originlock.rs), and the logs' daily step (logs.rs; a failure is one queue.log line, never the loop's end). The check runs as a process
// of its own, `prw-dev run health-check`, which the watchdog finds (watchdog/look.rs).
use super::originlock::{keep_lock, Origin};
use super::runners::runners;
use super::{logs, RealTmux, Tmux};
use crate::bundle::program_of;
use crate::cmds::files;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

const EVERY: Duration = Duration::from_secs(30);

/// The health check as a process of its own: `prw-dev run health-check`
fn command(tools: &Path) -> Command {
    let mut check = Command::new(program_of(tools));
    check.args(["run", "health-check"]).env("PR_WATCH_TOOLS", tools);
    check
}

/// The health check, run: its output dropped, its errors shown
fn check(tools: &Path) {
    let _ = command(tools).stdin(Stdio::null()).stdout(Stdio::null()).status();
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_watchdog_finds_the_check_this_loop_starts() {
        let check = command(Path::new("/t/dev"));
        let words: Vec<String> = check.get_args().map(|word| word.to_string_lossy().to_string()).collect();
        let line = format!("{} {}", check.get_program().to_string_lossy(), words.join(" ")); // as ps shows it
        assert!(crate::watchdog::look::is_health_check(&line), "{line}");
    }
}
