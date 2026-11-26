use super::process::Process;
use super::{short, ShipWorld};
use crate::program::Program;
use regex::Regex;
use std::ffi::OsStr;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::LazyLock;
use std::time::Instant;

/// The step `cargo` names when the program is not there
pub const CARGO_MISSING: &str = "cargo missing";
/// What nextest prints when a signal stops the run: the tests then running did not fail, the rest never ran
const STOPPED: &str = "Cancelling due to signal";
const CRATES: [&str; 2] = ["dev/board-window", "dev/ticketboard/crates/ticketboard"];
const JOBS: &str = "4"; // the rerun's tests at once
const FREE: [(&str, &[&str]); 2] = [
    ("fmt", &["fmt", "--check"]),
    (
        "clippy",
        &["clippy", "--all-targets", "--", "-D", "warnings"],
    ),
];
/// The test steps, under the lock; nextest runs no doctests; --no-fail-fast: a failure never leaves tests unrun
const LOCKED: [(&str, &[&str]); 2] = [
    ("test", &["nextest", "run", "--no-fail-fast"]),
    ("doctest", &["test", "--doc"]),
];

/// The files that start the check
static RUST: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(rust/|crates/|Cargo\.(toml|lock)$)").expect("a fixed pattern"));
/// The tests that check the devboard's `src` files: the app's shape guard and the shared UI rule test
const GUARD: [(&str, &[&str]); 2] = [
    (
        "test",
        &[
            "nextest",
            "run",
            "--no-fail-fast",
            "-p",
            "prw",
            "-E",
            "test(each_crate_holds_its_baseline)",
        ],
    ),
    (
        "test",
        &[
            "nextest",
            "run",
            "--no-fail-fast",
            "-p",
            "prw-ui",
            "--test",
            "rules",
        ],
    ),
];
static FAILED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^ *(?:FAIL|TIMEOUT|SIGTERM|SIGKILL|SIGSEGV|SIGABRT|ABORT|EXEC-FAIL|XFAIL) +\[[^\]]*\] +(?:\( *\d+/\d+\) +)?(\S+ \S+)").expect("a fixed pattern")
});
/// A line that starts a failed test's part of nextest's output
static FAIL_HEAD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^ *(?:FAIL|TIMEOUT|SIGTERM|SIGKILL|SIGSEGV|SIGABRT|ABORT|EXEC-FAIL|XFAIL) +\[")
        .expect("a fixed pattern")
});

/// The test steps, run: what they found failing
pub type Run<'a> = dyn FnMut() -> Vec<String> + 'a;
/// What runs the steps: it holds a cargo slot around them
pub type Around<'a> = dyn FnMut(&mut Run) -> Vec<String> + 'a;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Checks {
    pub app: bool,
    pub guard: bool,
    pub crates: Vec<&'static str>,
}

impl Checks {
    pub fn of(files: &[String]) -> Checks {
        Checks {
            app: files.iter().any(|path| Cargo::is_rust(path)),
            guard: files.iter().any(|path| Cargo::is_devboard_source(path)),
            crates: CRATES
                .into_iter()
                .filter(|dir| files.iter().any(|path| Checks::touches(dir, path)))
                .collect(),
        }
    }

    fn touches(dir: &str, path: &str) -> bool {
        path.strip_prefix(dir)
            .and_then(|rest| rest.strip_prefix('/'))
            .is_some_and(|rest| {
                rest.ends_with(".rs") || rest == "Cargo.toml" || rest == "Cargo.lock"
            })
    }

    pub fn is_empty(&self) -> bool {
        !self.app && !self.guard && self.crates.is_empty()
    }

    pub fn frees(&self) -> bool {
        self.app || !self.crates.is_empty()
    }
}

fn steps(checks: &Checks, tests: bool) -> Vec<(&'static str, Vec<String>)> {
    let owned = |args: &[&str]| args.iter().map(|a| a.to_string()).collect::<Vec<_>>();
    let mut all = vec![];
    if checks.app {
        all.extend(FREE.map(|(name, args)| (name, owned(args))));
    }
    for dir in &checks.crates {
        let manifest = format!("{dir}/Cargo.toml");
        all.extend(FREE.map(|(name, args)| {
            let mut words = owned(args);
            words.splice(1..1, ["--manifest-path".to_string(), manifest.clone()]);
            (name, words)
        }));
    }
    if tests {
        let locked: &[(&str, &[&str])] = if checks.app {
            &LOCKED
        } else if checks.guard {
            &GUARD
        } else {
            &[]
        };
        all.extend(locked.iter().map(|(name, args)| (*name, owned(args))));
    }
    all
}

/// Cargo's runs in one Rust workspace: its folder, the log they say into and the cargo program
pub struct Cargo<'a> {
    pub root: &'a Path,
    pub log: &'a Path,
    pub program: &'a Path,
}

impl Cargo<'_> {
    /// Whether that path starts the whole cargo check (and the check of the three systems)
    pub fn is_rust(path: &str) -> bool {
        RUST.is_match(path)
    }

    pub fn is_devboard_source(path: &str) -> bool {
        path.starts_with("dev/board-window/src/")
    }

    /// The count in nextest's Summary line ("925 tests run: 925 passed"); none when it has none
    pub fn ran_of(log: &str) -> Option<u64> {
        static RAN: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"(\d{1,9}) tests? run:").expect("a fixed pattern"));
        RAN.captures(log).and_then(|found| found[1].parse().ok())
    }

    /// The tests nextest names as failed, timed out or leaky in its output, each once ("FAIL [ 0.9s] ( 3/9) crate test_name")
    pub fn failed_tests(log: &str) -> Vec<String> {
        let mut found: Vec<String> = vec![];
        for name in log
            .lines()
            .filter_map(|line| FAILED.captures(line))
            .map(|m| m[1].to_string())
        {
            if !found.contains(&name) {
                found.push(name);
            }
        }
        found
    }

    /// The nextest filter that picks `name` ("<binary id>::<test>"): its crate, and the test as a lib test, or without its first
    /// part when that is an integration binary ("prw::testsuite"). No binary_id: nextest rejects the whole filter when none has it
    pub fn nextest_filter(name: &str) -> String {
        let mut parts = name.split("::");
        let package = parts.next().unwrap_or("");
        let rest: Vec<&str> = parts.collect();
        let bin = if rest.len() > 1 {
            format!(" | test(={})", rest[1..].join("::"))
        } else {
            String::new()
        };
        format!("package(={package}) & (test(={}){bin})", rest.join("::"))
    }

    /// The command that runs `name` alone
    pub fn alone_of(name: &str) -> String {
        format!("cargo nextest run -E '{}'", Self::nextest_filter(name))
    }

    /// One line per failed test, "FAIL <name>: <error>", the name as nextest's pair joined ("prw::testsuite::status::the_x"): the
    /// error is the first line with words after the next "panicked at" before the next FAIL line; "(no error line)" when there is none
    pub fn nextest_failures(log: &str) -> Vec<String> {
        let lines: Vec<&str> = log.split('\n').collect();
        let heads: Vec<usize> = (0..lines.len())
            .filter(|n| FAIL_HEAD.is_match(lines[*n]))
            .collect();
        let mut errors: Vec<(String, String)> = vec![];
        for (i, n) in heads.iter().enumerate() {
            let Some(name) = FAILED
                .captures(lines[*n])
                .map(|m| m[1].replacen(' ', "::", 1))
            else {
                continue;
            };
            let end = heads.get(i + 1).copied().unwrap_or(lines.len());
            let at = (n + 1..end).find(|k| lines[*k].contains("panicked at "));
            let error = at
                .and_then(|at| {
                    lines[at + 1..end]
                        .iter()
                        .map(|l| l.trim())
                        .find(|l| !l.is_empty())
                })
                .unwrap_or("");
            match errors.iter_mut().find(|known| known.0 == name) {
                Some(known) if !error.is_empty() => known.1 = error.to_string(), // nextest names a test again at its end, with its error
                Some(_) => {}
                None => errors.push((name, error.to_string())),
            }
        }
        errors
            .iter()
            .map(|(name, error)| {
                format!(
                    "FAIL {name}: {}",
                    if error.is_empty() {
                        "(no error line)"
                    } else {
                        error
                    }
                )
            })
            .collect()
    }

    pub fn check(w: &mut dyn ShipWorld, sha: &str) -> Option<(Vec<String>, String)> {
        let files = w.changed(sha);
        let checks = Checks::of(&files);
        if checks.is_empty() {
            return Some((vec![], String::new()));
        }
        let build = short(sha);
        if !w.fix_tree(sha) {
            w.say(&format!(
                "  the fix folder could not be put at {build} for cargo: stopping"
            ));
            return None;
        }
        let log = w.log_of("cargo", sha);
        w.say(&format!("  {build} runs cargo")); // the board names the step Check is on
        let bad = w.cargo(sha, &log, &checks);
        if bad.first().is_some_and(|step| step == CARGO_MISSING) {
            w.say(&format!("  cargo is not installed for {build}: stopping"));
            return None;
        }
        if bad.is_empty() {
            w.say(&format!("  {build} passes cargo"));
            return Some((vec![], String::new()));
        }
        w.say(&format!("  {build} fails cargo: {}", bad.join(" ")));
        Some((bad, log))
    }

    /// Where a folder's Rust workspace is: the folder itself when its Cargo.toml has `[workspace]`, else rust/
    pub fn rust_root(folder: &Path) -> PathBuf {
        let toml = fs::read_to_string(folder.join("Cargo.toml")).unwrap_or_default();
        if toml.lines().any(|line| line.starts_with("[workspace]")) {
            folder.to_path_buf()
        } else {
            folder.join("rust")
        }
    }

    /// Cargo's own folder, ~/.cargo: its programs in bin/, and the two cargo slots of this Mac's builds
    pub fn home() -> PathBuf {
        PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".cargo")
    }

    pub fn slots_beside(first: &Path) -> [PathBuf; 2] {
        [
            first.to_path_buf(),
            PathBuf::from(format!("{}.2", first.display())),
        ]
    }

    pub fn slots_in(home: &Path) -> [PathBuf; 2] {
        Self::slots_beside(&home.join("prw-test.lock"))
    }

    pub fn holders(home: &Path, read: &mut dyn FnMut(&Path) -> Option<String>) -> Vec<String> {
        Self::slots_in(home)
            .iter()
            .filter_map(|slot| read(&slot.join("pid")))
            .map(|pid| pid.trim().to_string())
            .filter(|pid| !pid.is_empty())
            .collect()
    }

    /// Those tests alone (cargo nextest, every one run though one fails) in the Rust workspace of `folder`, what it says into
    /// `log`: whether they passed. Cargo that did not start is said in the log
    pub fn alone(folder: &Path, log: &Path, tests: &[String]) -> bool {
        let cargo = Program::cargo();
        let Ok(out) = fs::File::create(log) else {
            return false;
        };
        let Ok(errors) = out.try_clone() else {
            return false;
        };
        let filter = tests
            .iter()
            .map(|test| Self::nextest_filter(test))
            .collect::<Vec<_>>()
            .join(" | ");
        let mut run = Command::new(&cargo);
        run.args(["nextest", "run", "--no-fail-fast", "-E", &filter])
            .current_dir(Self::rust_root(folder))
            .stdin(Stdio::null())
            .stdout(out)
            .stderr(errors);
        Process::own_env(&mut run);
        let ran = run.status();
        if let Err(why) = &ran {
            Self::add(log, &format!("{}: {why}\n", cargo.display()));
        }
        ran.is_ok_and(|status| status.success())
    }

    /// "took 3m 12s": how long a cargo step ran, so a slow check shows where its time went
    pub fn took(seconds: u64) -> String {
        if seconds < 60 {
            format!("took {seconds}s")
        } else {
            format!("took {}m {}s", seconds / 60, seconds % 60)
        }
    }

    fn add(log: &Path, text: &str) {
        if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(log) {
            let _ = file.write_all(text.as_bytes());
        }
    }

    /// Whether a signal stopped the run whose output is `part`
    fn stopped(part: &str) -> bool {
        part.contains(STOPPED)
    }

    pub fn run(
        &self,
        checks: &Checks,
        around: &mut Around,
        on_flakes: &mut dyn FnMut(&[String]),
    ) -> Vec<String> {
        self.run_steps(&steps(checks, true), around, on_flakes)
    }

    pub fn free(&self, checks: &Checks) -> Vec<String> {
        self.run_steps(
            &steps(checks, false),
            &mut |run: &mut Run| run(),
            &mut |_| {},
        )
    }

    fn run_steps(
        &self,
        steps: &[(&str, Vec<String>)],
        around: &mut Around,
        on_flakes: &mut dyn FnMut(&[String]),
    ) -> Vec<String> {
        let _ = self.log.parent().map(fs::create_dir_all);
        if let Err(why) = fs::write(self.log, "") {
            Process::give_up(&format!("{}: {why}", self.log.display())); // no log, no check: a step that cannot write is no failing step
        }
        if !self.program.exists() {
            Self::add(
                self.log,
                &format!("{}: not found\n", self.program.display()),
            );
            return vec![CARGO_MISSING.to_string()];
        }
        around(&mut || self.first_failing(steps, on_flakes))
    }

    fn spawn<S: AsRef<OsStr>>(&self, args: &[S], into: &Path, afresh: bool) -> (i32, String) {
        let file = if afresh {
            fs::File::create(into)
        } else {
            OpenOptions::new().create(true).append(true).open(into)
        };
        let Ok((out, err)) = file.and_then(|f| Ok((f.try_clone()?, f))) else {
            return (1, format!("{}: not written", into.display()));
        };
        let mut step = Command::new(self.program);
        step.args(args)
            .current_dir(self.root)
            .stdin(Stdio::null())
            .stdout(out)
            .stderr(err);
        Process::own_env(&mut step);
        match step.status() {
            Ok(status) => (status.code().unwrap_or(1), String::new()),
            Err(why) => (1, why.to_string()),
        }
    }

    /// The tests that failed in nextest's run, run once more alone, 4 at a time (the maintainer, 2026-11-02: a loaded Mac failed 10
    /// tests that passed alone): the ones that fail again. `tests` are "binary name" pairs
    fn rerun_alone(&self, tests: &[String]) -> Vec<String> {
        let filter: Vec<String> = tests
            .iter()
            .map(|t| Self::nextest_filter(&t.replacen(' ', "::", 1)))
            .collect();
        let again = PathBuf::from(format!("{}.rerun", self.log.display()));
        Self::add(
            self.log,
            &format!(
                "rerunning {} failed test(s) alone, {JOBS} at a time (see {})\n",
                tests.len(),
                again.display()
            ),
        );
        if self
            .spawn(
                &[
                    "nextest",
                    "run",
                    "--no-fail-fast",
                    "--test-threads",
                    JOBS,
                    "-E",
                    &filter.join(" | "),
                ],
                &again,
                true,
            )
            .0
            == 0
        {
            return vec![];
        }
        let still = Self::failed_tests(&fs::read_to_string(&again).unwrap_or_default());
        if still.is_empty() {
            tests.to_vec()
        } else {
            still
        } // it named none (it did not start): the first failures stand
    }

    /// One step into the log, with its clock time and how long it took: the step and the tests nextest named when it failed
    fn step(&self, name: &str, args: &[String]) -> Vec<String> {
        Self::add(
            self.log,
            &format!(
                "$ cargo {} ({})\n",
                args.join(" "),
                jiff::Zoned::now().strftime("%H:%M:%S")
            ),
        );
        let before = fs::metadata(self.log).map_or(0, |m| m.len() as usize);
        let began = Instant::now();
        let (status, why) = self.spawn(args, self.log, false);
        Self::add(
            self.log,
            &format!(
                "{}\n",
                Self::took((began.elapsed().as_millis() as f64 / 1000.0).round() as u64)
            ),
        );
        if !why.is_empty() {
            Self::add(self.log, &format!("{}: {why}\n", self.program.display()));
        }
        if status == 0 {
            return vec![];
        }
        let all = fs::read_to_string(self.log).unwrap_or_default();
        let part = all.get(before..).unwrap_or(&all);
        if Self::stopped(part) {
            return vec![name.to_string(), STOPPED.to_string()];
        }
        std::iter::once(name.to_string())
            .chain(Self::failed_tests(part))
            .collect()
    }

    /// The first of `steps` that fails. Failed tests rerun alone once; those that pass then are flakes, and the step passes when
    /// none fails twice. A run a signal stopped (tests never ran, none failed) runs again whole, no flakes named; stopped twice,
    /// the step fails alone (the log says why)
    fn first_failing(
        &self,
        steps: &[(&str, Vec<String>)],
        on_flakes: &mut dyn FnMut(&[String]),
    ) -> Vec<String> {
        for (name, args) in steps {
            let mut bad = self.step(name, args);
            if bad.get(1).is_some_and(|t| t == STOPPED) {
                bad = self.step(name, args);
                if bad.get(1).is_some_and(|t| t == STOPPED) {
                    return vec![name.to_string()];
                }
            }
            if bad.len() > 1 && bad[0] == "test" {
                let still = self.rerun_alone(&bad[1..]);
                let flakes: Vec<String> = bad[1..]
                    .iter()
                    .filter(|t| !still.contains(t))
                    .cloned()
                    .collect();
                if !flakes.is_empty() {
                    on_flakes(&flakes);
                }
                bad = if still.is_empty() {
                    vec![]
                } else {
                    std::iter::once("test".to_string()).chain(still).collect()
                };
            }
            if !bad.is_empty() {
                return bad;
            }
        }
        vec![]
    }
}
