// Which commit a window was built from, and whether main has newer window code (Restart to update, restart.rs).
// Only the files the window runs count: a commit that changes only tests/ or examples/ builds the same program, and
// one that changes only a dev command (the hooks, topics, the guard, away, the moved commands) builds the program
// quietly (restart::rebuild) and leaves the window as it is (the maintainer, 2026-11-06). Std only, so build.rs shares
// this file.
use std::path::Path;
use std::process::Command;

/// The files and folders of the crate that go into the program
pub const BUILT_FROM: [&str; 5] = ["src", "assets", "fixtures", "Cargo.toml", "Cargo.lock"];

/// The program files only a command runs, never the window: the dev guard and its rules, the hooks, away, the
/// moved commands that the window's own code does not import (cmds/mod.rs, files, usage and restart stay window code)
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

/// Which commit the program is built from, as git tells it
pub struct Stamp;

impl Stamp {
    /// The pathspec of the window's code: the program files without the command-only ones
    pub fn window_from() -> Vec<String> {
        let skipped = COMMAND_ONLY.iter().map(|p| format!(":(exclude){p}"));
        BUILT_FROM
            .iter()
            .map(|p| p.to_string())
            .chain(skipped)
            .collect()
    }

    /// The newest commit of `rev` that changed a window file, run in `crate_dir`; none when git cannot say
    pub fn newest(crate_dir: &Path, rev: &str) -> Option<String> {
        Self::newest_of(crate_dir, rev, &Self::window_from())
    }

    /// The newest commit of `rev` that changed any program file, command-only ones too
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

    /// Whether the built commit is older than main's newest window commit: git knows it, it is not that commit, and
    /// main's is not already inside it. Behind main and rebased away (diverged) are older; ahead of main (a side
    /// branch), no stamp, the same and a commit git cannot place are not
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
