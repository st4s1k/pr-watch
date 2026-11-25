// The window part of the dev side's check: cargo nextest run and cargo test --doc in board-window/, the full suite (DECISIONS:
// Rust tests run under nextest everywhere). The runner takes the cargo lock for it; builders run their own tests by name. The
// tests a failed run names run once more, alone (the maintainer, 2026-11-05): one that passes then is a flake, a line in
// flaky.log, and the part goes on.
use super::Check;
use crate::cmds::devhome::DevHome;
use crate::cmds::devsetup::Setup;
use crate::ship::cargo::Cargo;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The window's tests part of the check, as one type
pub struct WindowTests;

impl WindowTests {
    /// The flaky log: PRW_FLAKY_LOG, else the main checkout's ~/.pr-watch-dev/state/flaky.log (from a worktree too), else the tools folder's
    fn flaky_log(tools: &Path) -> PathBuf {
        if let Some(path) = std::env::var_os("PRW_FLAKY_LOG").filter(|path| !path.is_empty()) {
            return PathBuf::from(path);
        }
        let common = Setup::git(
            tools,
            &["rev-parse", "--path-format=absolute", "--git-common-dir"],
        );
        let checkout = common.as_deref().and_then(|dir| Path::new(dir).parent());
        checkout.map_or_else(
            || DevHome::of(&tools).join("state/flaky.log"),
            |top| DevHome::of(top.join("dev")).join("state/flaky.log"),
        )
    }

    /// The flaky log's lines for the tests that passed alone, each "<binary>::<test>"
    fn flaky_lines(at: &str, sha: &str, tests: &[String]) -> String {
        tests
            .iter()
            .map(|test| format!("{at} {sha} {test}\n"))
            .collect()
    }

    /// The tests that failed, then passed alone, named in the flaky log with the commit they ran on ("unknown" with no git)
    fn name_flaky(tools: &Path, tests: &[String]) {
        let sha =
            Setup::git(tools, &["rev-parse", "--short=7", "HEAD"]).filter(|sha| !sha.is_empty());
        let log = Self::flaky_log(tools);
        let _ = log.parent().map(fs::create_dir_all);
        if let Ok(mut file) = fs::OpenOptions::new().create(true).append(true).open(log) {
            let _ = file.write_all(
                Self::flaky_lines(
                    &crate::queue::Queue::now(),
                    sha.as_deref().unwrap_or("unknown"),
                    tests,
                )
                .as_bytes(),
            );
        }
    }

    /// Whether the commits since main change the window's code or the code-shape baseline: that test counts them too
    /// (a tools commit broke main on 2026-11-14 with the count one over). No git, or no main: no
    fn shape_changed(tools: &Path) -> bool {
        Check::changed(tools, |path| {
            path.starts_with("dev/board-window/src/")
                || path == "crates/prw/tests/testsuite/code_shape.json"
        })
    }

    /// The window's tests, then its doctests (then the code-shape and UI rule tests, when the commits change what they count): whether they
    /// passed, and all they said
    pub fn run(tools: &Path, tmp: Option<&Path>) -> (bool, String) {
        let cargo = std::env::var_os("CARGO")
            .filter(|path| !path.is_empty())
            .map_or_else(crate::program::Program::cargo, PathBuf::from);
        let manifest = tools.join("board-window/Cargo.toml");
        let nextest = |more: &[&str]| {
            let mut cmd = Command::new(&cargo);
            cmd.args(["nextest", "run", "--manifest-path"])
                .arg(&manifest)
                .args(more);
            cmd
        };
        let (passed, mut said) = Check::command(&mut nextest(&[]), tmp);
        if !passed {
            let tests: Vec<String> = Cargo::failed_tests(&said)
                .iter()
                .map(|test| test.replacen(' ', "::", 1))
                .collect(); // "<binary> <test>" in nextest's lines
            if tests.is_empty() {
                return (false, said);
            }
            let filter = tests
                .iter()
                .map(|test| Cargo::nextest_filter(test))
                .collect::<Vec<_>>()
                .join(" | ");
            said += &format!("rerunning {} failed test(s) alone\n", tests.len());
            let (alone, again) =
                Check::command(&mut nextest(&["--no-fail-fast", "-E", &filter]), tmp);
            said += &again;
            if !alone {
                return (false, said);
            }
            Self::name_flaky(tools, &tests);
            said += "flaky, passed alone: named in flaky.log\n";
        }
        let mut doc = Command::new(&cargo);
        doc.args(["test", "--doc", "--manifest-path"])
            .arg(&manifest);
        let (passed, docs) = Check::command(&mut doc, tmp);
        said += &docs;
        if !passed || !Self::shape_changed(tools) {
            return (passed, said);
        }
        let mut shape = Command::new(&cargo); // the repo's own test, not the window's
        shape
            .args(["nextest", "run", "--manifest-path"])
            .arg(tools.join("../Cargo.toml"));
        shape.args([
            "-p",
            "prw",
            "--test",
            "testsuite",
            "-E",
            "test(each_crate_holds_its_baseline)",
        ]);
        let (passed, shaped) = Check::command(&mut shape, tmp);
        said += &shaped;
        if !passed {
            return (false, said);
        }
        let mut rules = Command::new(&cargo);
        rules
            .args(["nextest", "run", "--manifest-path"])
            .arg(tools.join("../Cargo.toml"));
        rules.args(["-p", "prw-ui", "--test", "rules"]);
        let (passed, ruled) = Check::command(&mut rules, tmp);
        (passed, said + &ruled)
    }
}
