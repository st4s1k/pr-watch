use super::Check;
use crate::cmds::devhome::DevHome;
use crate::cmds::devsetup::Setup;
use crate::ship::cargo::Cargo;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

pub struct WindowTests;

impl WindowTests {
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
            || DevHome::of(tools).join("state/flaky.log"),
            |top| DevHome::of(top.join("dev")).join("state/flaky.log"),
        )
    }

    fn flaky_lines(at: &str, sha: &str, tests: &[String]) -> String {
        tests
            .iter()
            .map(|test| format!("{at} {sha} {test}\n"))
            .collect()
    }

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

    fn shape_changed(tools: &Path) -> bool {
        Check::changed(tools, |path| {
            Cargo::is_devboard_source(path)
                || path == "crates/prw/tests/testsuite/code_shape.json"
                || path == "crates/prw/tests/testsuite/code_comments.json"
        })
    }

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
                .collect();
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
        let mut shape = Command::new(&cargo);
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
