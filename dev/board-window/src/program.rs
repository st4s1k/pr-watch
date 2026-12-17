use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const PROGRAM: &str = "board-window/target/release/prw-dev";
pub const UTILITY: &str = "/usr/sbin/taskpolicy -c utility caffeinate -i";

pub struct Program;

impl Program {
    pub fn of(tools: &Path) -> PathBuf {
        tools.join(PROGRAM)
    }

    pub fn run_line(tools: &Path) -> String {
        format!("{} run", Self::of(tools).display())
    }

    pub fn utility_line(tools: &Path) -> String {
        format!("{UTILITY} {}", Self::run_line(tools))
    }

    pub fn part(tools: &Path) -> Command {
        let mut part = Command::new(Self::of(tools));
        part.arg("run").env("PR_WATCH_TOOLS", tools);
        part
    }

    pub fn cargo() -> PathBuf {
        PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".cargo/bin/cargo")
    }

    pub fn cargo_of_env() -> PathBuf {
        std::env::var_os("CARGO")
            .filter(|path| !path.is_empty())
            .map_or_else(Self::cargo, PathBuf::from)
    }

    pub fn cargo_run(tools: &Path) -> Command {
        let mut part = Command::new(Self::cargo());
        part.args(["run", "-q", "--release", "--manifest-path"])
            .arg(tools.join("board-window/Cargo.toml"))
            .args(["--bin", "prw-dev", "--", "run"]);
        part
    }

    pub fn tools_of(exe: &Path) -> Option<PathBuf> {
        let real = fs::canonicalize(exe).ok()?;
        let tools = real.ancestors().nth(4)?;
        tools
            .join("board-window/Cargo.toml")
            .is_file()
            .then(|| tools.to_path_buf())
    }
}
