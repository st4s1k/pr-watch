use std::path::Path;
use std::process::Command;

pub const BUILT_FROM: [&str; 5] = ["src", "assets", "fixtures", "Cargo.toml", "Cargo.lock"];

pub const COMMAND_ONLY: [&str; 15] = [
    "src/bin",
    "src/guard.rs",
    "src/away.rs",
    "src/held.rs",
    "src/livestate.rs",
    "src/topics.rs",
    "src/settle.rs",
    "src/cmds/endsession.rs",
    "src/cmds/gateset.rs",
    "src/cmds/lanemark.rs",
    "src/cmds/overlap.rs",
    "src/cmds/setsetting.rs",
    "src/cmds/switches.rs",
    "src/cmds/groomcheck",
    "src/cmds/devsetup",
];

pub struct Stamp;

impl Stamp {
    pub fn window_from() -> Vec<String> {
        let skipped = COMMAND_ONLY.iter().map(|p| format!(":(exclude){p}"));
        BUILT_FROM
            .iter()
            .map(std::string::ToString::to_string)
            .chain(skipped)
            .collect()
    }

    pub fn newest(crate_dir: &Path, rev: &str) -> Option<String> {
        let out = Command::new("git")
            .arg("-C")
            .arg(crate_dir)
            .args(["log", "-1", "--format=%H", rev, "--"])
            .args(Self::window_from())
            .output()
            .ok()?;
        let sha = String::from_utf8_lossy(&out.stdout).trim().to_string();
        (out.status.success() && !sha.is_empty()).then_some(sha)
    }
}
