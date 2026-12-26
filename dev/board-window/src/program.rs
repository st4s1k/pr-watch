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

    pub fn utility_argv(tools: &Path, args: &[&str]) -> Vec<String> {
        let mut argv: Vec<String> = UTILITY.split_whitespace().map(String::from).collect();
        argv.push(Self::of(tools).display().to_string());
        argv.push("run".to_string());
        argv.extend(args.iter().map(|a| (*a).to_string()));
        argv
    }

    pub fn part(tools: &Path) -> Command {
        let mut part = Command::new(Self::of(tools));
        part.arg("run").env("PR_WATCH_TOOLS", tools);
        part
    }

    pub fn cargo() -> PathBuf {
        crate::ship::cargo::Cargo::home().join("bin/cargo")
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

    pub fn check_line(dev: &str, parts: &str) -> String {
        format!(
            "$HOME/.cargo/bin/cargo run -q --release --manifest-path {dev}board-window/Cargo.toml \
             --bin prw-dev -- run check --no-update {parts}"
        )
    }

    pub fn tools_of(exe: &Path) -> Option<PathBuf> {
        let real = fs::canonicalize(exe).ok()?;
        let tools = real.ancestors().nth(4)?;
        tools
            .join("board-window/Cargo.toml")
            .is_file()
            .then(|| tools.to_path_buf())
    }

    pub fn main_checkout(at: &Path) -> Option<PathBuf> {
        let common = crate::cmds::devsetup::Setup::git(
            at,
            &["rev-parse", "--path-format=absolute", "--git-common-dir"],
        )?;
        Path::new(&common).parent().map(Path::to_path_buf)
    }
}
