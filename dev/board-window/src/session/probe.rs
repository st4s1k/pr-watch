use super::ends::Ends;
use super::world::Real;
use crate::ship::process::Process;
use prw_core::cli::Cli;
use std::process::Command;
use std::time::Duration;

const LIMIT: Duration = Duration::from_secs(90);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Probe {
    Answered,
    Refused,
    Unclear,
}

impl Probe {
    pub fn claude() -> Probe {
        let mut claude = Command::new(Real::bin(Cli::Claude.word()));
        claude.args(Cli::Claude.provider().info().login_probe_args);
        let Ok(Some(ran)) = Process::output_within(&mut claude, LIMIT) else {
            return Probe::Unclear;
        };
        Self::of(
            ran.status.success(),
            &String::from_utf8_lossy(&ran.stdout),
            &String::from_utf8_lossy(&ran.stderr),
        )
    }

    pub fn of(success: bool, out: &str, err: &str) -> Probe {
        if Ends::claude_refused(out, err) {
            Probe::Refused
        } else if success && !out.trim().is_empty() && !Ends::limited(out, err) {
            Probe::Answered
        } else {
            Probe::Unclear
        }
    }
}

#[cfg(test)]
#[path = "tests/probe.rs"]
mod tests;
