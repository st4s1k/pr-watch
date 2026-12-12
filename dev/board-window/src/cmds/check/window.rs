use super::fmt::FmtTests;
use super::lints::LintTests;
use super::ticketboard::TicketboardTests;
use super::Check;
use crate::cmds::devhome::DevHome;
use crate::cmds::devsetup::Setup;
use crate::dayfixture::DayFixture;
use crate::program::Program;
use crate::ship::cargo::{Cargo, GUARD_TESTS, RULES_TESTS};
use crate::ship::packages::Packages;
use std::fmt::Write as _;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

pub type Step<'a> = Box<dyn FnMut() -> (bool, String) + 'a>;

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
        tests.iter().fold(String::new(), |mut out, test| {
            let _ = writeln!(out, "{at} {sha} {test}");
            out
        })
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
                || path == "crates/ticket-workflow/tests/testsuite/code_shape.json"
        })
    }

    pub fn devpanes_touched(path: &str) -> bool {
        path.starts_with("dev/board-window/src/")
            || path.starts_with("crates/ui/")
            || path.starts_with("crates/window/")
    }

    pub fn runs_devpanes(changed: &[String]) -> bool {
        changed.iter().any(|path| Self::devpanes_touched(path))
    }

    pub fn devpanes_args() -> &'static [&'static str] {
        &[
            "-p",
            "prw-window",
            "--features",
            "dev",
            "--test",
            "all",
            "-E",
            "test(/^devpanes::/)",
        ]
    }

    pub fn run(tools: &Path, tmp: Option<&Path>) -> (bool, String) {
        let cargo = Program::cargo_of_env();
        let manifest = tools.join("board-window/Cargo.toml");
        let root = tools.join("../Cargo.toml");
        let packages = Packages::read(&tools.join(".."));
        let guard = |more: &[&str]| {
            let mut cmd = Command::new(&cargo);
            cmd.args(["nextest", "run", "--no-fail-fast", "--manifest-path"])
                .arg(&root)
                .args(more);
            cmd
        };
        let mut quick: Vec<Step> = vec![
            Box::new(|| FmtTests::run(tools, tmp)),
            Box::new(|| LintTests::run(tools, tmp)),
            Box::new(|| {
                let mut rules = guard(&[
                    "-p",
                    "prw-ui",
                    "--test",
                    "all",
                    "--no-tests=fail",
                    "-E",
                    RULES_TESTS,
                ]);
                Self::when_shape_changed(tools, || Check::command(&mut rules, tmp))
            }),
            Box::new(|| {
                let mut shape = guard(&[
                    "-p",
                    &packages.guard,
                    "--test",
                    "testsuite",
                    "-E",
                    GUARD_TESTS,
                ]);
                Self::when_shape_changed(tools, || Check::command(&mut shape, None))
            }),
            Box::new(|| {
                let mut doc = Command::new(&cargo);
                doc.args(["test", "--doc", "--manifest-path"])
                    .arg(&manifest);
                Check::command(&mut doc, tmp)
            }),
        ];
        let mut slow: Vec<Step> = vec![
            Box::new(|| Self::nextest(tools, tmp)),
            Box::new(|| {
                let mut devpanes = guard(Self::devpanes_args());
                Self::when_devpanes_changed(tools, || Check::command(&mut devpanes, None))
            }),
            Box::new(|| TicketboardTests::run(tools, tmp)),
        ];
        Self::quick_then_slow(&mut quick, &mut slow)
    }

    pub fn quick_then_slow(quick: &mut [Step], slow: &mut [Step]) -> (bool, String) {
        let (passed, mut said) = Self::every(quick);
        if !passed {
            return (false, said);
        }
        let (passed, more) = Self::every(slow);
        said += &more;
        (passed, said)
    }

    fn every(steps: &mut [Step]) -> (bool, String) {
        let (mut well, mut bad) = (String::new(), String::new());
        for step in steps {
            let (passed, output) = step();
            if passed {
                well += &output;
            } else {
                for line in Check::tail(&output) {
                    let _ = writeln!(bad, "{line}");
                }
            }
        }
        if bad.is_empty() {
            (true, well)
        } else {
            (false, bad)
        }
    }

    fn when_shape_changed(tools: &Path, run: impl FnOnce() -> (bool, String)) -> (bool, String) {
        if Self::shape_changed(tools) {
            run()
        } else {
            (true, String::new())
        }
    }

    fn when_devpanes_changed(tools: &Path, run: impl FnOnce() -> (bool, String)) -> (bool, String) {
        if Self::runs_devpanes(&Check::changed_files(tools)) {
            run()
        } else {
            (true, String::new())
        }
    }

    fn nextest(tools: &Path, tmp: Option<&Path>) -> (bool, String) {
        let _clean = CleanFixtures(tmp);
        let cargo = Program::cargo_of_env();
        let manifest = tools.join("board-window/Cargo.toml");
        let nextest = |more: &[&str]| {
            let mut cmd = Command::new(&cargo);
            cmd.args(["nextest", "run", "--manifest-path"])
                .arg(&manifest)
                .args(more);
            cmd
        };
        let (passed, mut said) = Check::command(&mut nextest(&[]), tmp);
        if passed {
            return (true, said);
        }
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
        let _ = writeln!(said, "rerunning {} failed test(s) alone", tests.len());
        let (alone, again) = Check::command(&mut nextest(&["--no-fail-fast", "-E", &filter]), tmp);
        said += &again;
        if !alone {
            return (false, said);
        }
        Self::name_flaky(tools, &tests);
        said += "flaky, passed alone: named in flaky.log\n";
        (true, said)
    }
}

struct CleanFixtures<'a>(Option<&'a Path>);

impl Drop for CleanFixtures<'_> {
    fn drop(&mut self) {
        if let Some(dir) = self.0 {
            DayFixture::remove_fixtures(dir);
        }
    }
}
