// The devboard's program as its tools folder holds it: where it is built, and the commands that start a part of it
// (`prw-dev run ...`) or build it first.
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Where the built program is, from the tools folder: every part it starts of its own, and every reader that finds one in ps
pub const PROGRAM: &str = "board-window/target/release/prw-dev";

/// The built program of a tools folder
pub struct Program;

impl Program {
    /// The built program of that tools folder
    pub fn of(tools: &Path) -> PathBuf {
        tools.join(PROGRAM)
    }

    /// The start of every command line that names a part: "<program> run" (a tmux session, a hook, a merge driver)
    pub fn run_line(tools: &Path) -> String {
        format!("{} run", Self::of(tools).display())
    }

    /// One part of the program as a process of its own in that tools folder: `prw-dev run`, its words still to add
    pub fn part(tools: &Path) -> Command {
        let mut part = Command::new(Self::of(tools));
        part.arg("run").env("PR_WATCH_TOOLS", tools);
        part
    }

    /// cargo by its path, never through PATH (a hook's or a LaunchAgent's PATH has none)
    pub fn cargo() -> PathBuf {
        PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".cargo/bin/cargo")
    }

    /// The same part from that folder's own code, built first (a landing checks a worktree whose program is not built yet):
    /// `cargo run ... -- run`, its words still to add
    pub fn cargo_run(tools: &Path) -> Command {
        let mut part = Command::new(Self::cargo());
        part.args(["run", "-q", "--release", "--manifest-path"])
            .arg(tools.join("board-window/Cargo.toml"))
            .args(["--bin", "prw-dev", "--", "run"]);
        part
    }

    /// The tools folder of a program at <tools>/board-window/target/release/prw-dev (a link is followed); none when that folder
    /// holds no board-window/Cargo.toml, the mark of a tools folder
    pub fn tools_of(exe: &Path) -> Option<PathBuf> {
        let real = fs::canonicalize(exe).ok()?;
        let tools = real.ancestors().nth(4)?;
        tools
            .join("board-window/Cargo.toml")
            .is_file()
            .then(|| tools.to_path_buf())
    }
}
