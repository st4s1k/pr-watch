// Which commit a program was built from, and whether main has newer program code (Restart to update, restart.rs).
// Only the files that go into the program count: a commit that changes only tests/ or examples/ builds the same
// program. Std only, so build.rs shares this file.
use std::path::Path;
use std::process::Command;

/// The files and folders of the crate that go into the program
pub const BUILT_FROM: [&str; 5] = ["src", "assets", "fixtures", "Cargo.toml", "Cargo.lock"];

/// The newest commit of `rev` that changed a program file, run in `crate_dir`; none when git cannot say
pub fn newest(crate_dir: &Path, rev: &str) -> Option<String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(crate_dir)
        .args(["log", "-1", "--format=%H", rev, "--"])
        .args(BUILT_FROM)
        .output()
        .ok()?;
    let sha = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (out.status.success() && !sha.is_empty()).then_some(sha)
}

/// Whether `built` is a strict ancestor of main's newest program commit. No stamp, a commit git cannot place, the
/// same, a newer one and a commit off main are all false
pub fn older(crate_dir: &Path, built: Option<&str>) -> bool {
    let (Some(built), Some(main)) = (built, newest(crate_dir, "main")) else {
        return false;
    };
    built != main
        && Command::new("git")
            .arg("-C")
            .arg(crate_dir)
            .args(["merge-base", "--is-ancestor", built, &main])
            .output()
            .is_ok_and(|o| o.status.success())
}
