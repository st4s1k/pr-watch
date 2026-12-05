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
        Self::newest_of(crate_dir, rev, &Self::window_from())
    }

    pub fn newest_program(crate_dir: &Path, rev: &str) -> Option<String> {
        Self::newest_of(crate_dir, rev, &BUILT_FROM.map(String::from))
    }

    fn newest_of(crate_dir: &Path, rev: &str, paths: &[String]) -> Option<String> {
        let out = Command::new("git")
            .arg("-C")
            .arg(crate_dir)
            .args(["log", "-1", "--format=%H", rev, "--"])
            .args(paths)
            .output()
            .ok()?;
        let sha = String::from_utf8_lossy(&out.stdout).trim().to_string();
        (out.status.success() && !sha.is_empty()).then_some(sha)
    }

    pub fn older(crate_dir: &Path, built: Option<&str>) -> bool {
        let (Some(built), Some(main)) = (built, Self::newest(crate_dir, "main")) else {
            return false;
        };
        let git_ok = |args: &[&str]| {
            Command::new("git")
                .arg("-C")
                .arg(crate_dir)
                .args(args)
                .output()
                .is_ok_and(|o| o.status.success())
        };
        built != main
            && git_ok(&["cat-file", "-e", &format!("{built}^{{commit}}")])
            && !git_ok(&["merge-base", "--is-ancestor", &main, built])
    }
}
