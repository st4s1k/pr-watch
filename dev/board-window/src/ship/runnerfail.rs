use crate::cmds::systemsrun::Step;

const SETUP_STEPS: [&str; 5] = [
    "Set up job",
    "Run actions/checkout@v4",
    "Rust",
    "Stubs and git",
    "Archiver stand-in",
];
const NETWORK_TEXTS: [&str; 5] = [
    "unable to access 'https://github.com",
    "Failed to connect to github.com",
    "RPC failed; curl",
    "GnuTLS recv error",
    "no such command: `nextest`",
];

pub struct RunnerFailure;

impl RunnerFailure {
    pub fn why(steps: &[Step], log: &str) -> Option<String> {
        let failed = steps.iter().find(|s| s.conclusion == "failure")?;
        if !SETUP_STEPS.contains(&failed.name.as_str()) {
            return None;
        }
        let text = NETWORK_TEXTS.iter().find(|t| log.contains(**t))?;
        Some(format!("step {}: {text}", failed.name))
    }
}
