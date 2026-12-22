use super::clock::Clock;
use super::lints::Lints;
use super::packages::Packages;
use super::process::Process;
use super::release::ShipRelease;
use super::steps::Steps;
use super::{short, wait_for_room, ShipWorld};
use crate::diskfull::DiskFull;
use crate::program::Program;
use crate::whole::Whole;
use regex::Regex;
use std::ffi::OsStr;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::LazyLock;
use std::time::Instant;

pub const CARGO_MISSING: &str = "cargo missing";
pub const GUARD_TESTS: &str = "test(/^code::/)";
pub const RULES_TESTS: &str = "test(/^rules::/)";
pub const DISK_FULL: &str = "disk full";
const STOPPED: &str = "Cancelling due to signal";
const LOST: &str = "[double-spawn] failed to exec";
pub(crate) const CRATES: [&str; 3] = [
    "dev/board-window",
    "dev/ticketboard/crates/ticketboard",
    "dev/cargo-slot",
];
const PACKAGES: [&str; 3] = ["prw-dev", "ticketboard", "prw-cargo-slot"];
pub(super) const BOARD_CRATE: &str = "dev/board-window";
pub const BOARD_CRATES: [&str; 13] = [
    "crates/ui",
    "crates/core",
    "crates/types",
    "crates/processes",
    "crates/answers",
    "crates/action",
    "crates/store",
    "crates/adapters",
    "crates/features/install",
    "crates/features/settings",
    "crates/features/updates",
    "crates/features/errors",
    "crates/features/writing",
];
pub const BUILT_WITH_BOARD: [&str; 2] = ["crates/app", "crates/window"];
const JOBS: &str = "4";
const FMT: (&str, &[&str]) = ("fmt", &["fmt", "--check"]);
const CLIPPY: (&str, &[&str]) = (Lints::STEP, &Lints::ARGS);
const DOCTEST: (&str, &[&str]) = ("doctest", &["test", "--doc"]);

const CLOUD_CLIPPY: [&str; 7] = [
    "--",
    "-D",
    "warnings",
    "-A",
    "clippy::unwrap_used",
    "-A",
    "clippy::expect_used",
];

static RUST: LazyLock<&'static Regex> = LazyLock::new(|| {
    lazy_regex::regex!(r"^(rust/|crates/|Cargo\.(toml|lock)$|\.config/nextest\.toml$)")
});
const RULES_ARGS: [&str; 10] = [
    "nextest",
    "run",
    "--no-fail-fast",
    "-p",
    "prw-ui",
    "--test",
    "all",
    "--no-tests=fail",
    "-E",
    RULES_TESTS,
];
static FAILED: LazyLock<&'static Regex> = LazyLock::new(|| {
    lazy_regex::regex!(
        r"^ *(?:FAIL|TIMEOUT|SIGTERM|SIGKILL|SIGSEGV|SIGABRT|ABORT|EXEC-FAIL|XFAIL) +\[[^\]]*\] +(?:\( *\d+/\d+\) +)?(\S+ \S+)"
    )
});
static FAIL_HEAD: LazyLock<&'static Regex> = LazyLock::new(|| {
    lazy_regex::regex!(
        r"^ *(?:FAIL|TIMEOUT|SIGTERM|SIGKILL|SIGSEGV|SIGABRT|ABORT|EXEC-FAIL|XFAIL) +\["
    )
});

pub type Run<'a> = dyn FnMut() -> Vec<String> + 'a;
pub type Around<'a> = dyn FnMut(&mut Run) -> Vec<String> + 'a;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Checks {
    pub app: bool,
    pub guard: bool,
    pub devboard: bool,
    pub crates: Vec<&'static str>,
    pub touched: Box<[String]>,
}

impl Checks {
    pub fn of(files: &[String]) -> Checks {
        Checks {
            app: files.iter().any(|path| Cargo::is_rust(path)),
            guard: files.iter().any(|path| Cargo::is_devboard_source(path)),
            devboard: files.iter().any(|path| Checks::devboard_uses(path)),
            crates: CRATES
                .into_iter()
                .filter(|dir| files.iter().any(|path| Checks::touches(dir, path)))
                .collect(),
            touched: Checks::touched(files),
        }
    }

    pub fn of_changed(files: Option<&[String]>) -> Checks {
        match files {
            Some(files) => Checks::of(files),
            None => Checks {
                app: true,
                guard: true,
                devboard: true,
                crates: CRATES.to_vec(),
                touched: Box::default(),
            },
        }
    }

    fn touched(files: &[String]) -> Box<[String]> {
        let mut dirs = vec![];
        for path in files.iter().filter(|path| Cargo::is_rust(path)) {
            let Some(dir) = Checks::crate_dir(path) else {
                return Box::default();
            };
            if !dirs.contains(&dir) {
                dirs.push(dir);
            }
        }
        dirs.into()
    }

    fn crate_dir(path: &str) -> Option<String> {
        let mut parts = path.strip_prefix("crates/")?.split('/');
        let mut dir = format!("crates/{}", parts.next()?);
        if dir == "crates/features" {
            dir = format!("{dir}/{}", parts.next()?);
        }
        parts.next().map(|_| dir)
    }

    fn devboard_uses(path: &str) -> bool {
        [BOARD_CRATE, "crates/host"]
            .iter()
            .chain(&BOARD_CRATES)
            .any(|dir| {
                path.strip_prefix(dir)
                    .is_some_and(|rest| rest.starts_with('/'))
            })
    }

    pub fn sets_up_ci(path: &str) -> bool {
        path == ".github/workflows/linux-check.yml" || path.starts_with(".github/actions/")
    }

    pub(super) fn build_with_board(files: &[String]) -> bool {
        let changed = |dir: &&str| files.iter().any(|path| Checks::touches(dir, path));
        BUILT_WITH_BOARD.iter().any(changed)
    }

    fn touches(dir: &str, path: &str) -> bool {
        path.strip_prefix(dir)
            .and_then(|rest| rest.strip_prefix('/'))
            .is_some_and(|rest| {
                Path::new(rest).extension().is_some_and(|e| e == "rs")
                    || ["Cargo.toml", "Cargo.lock", "clippy.toml"].contains(&rest)
                    || rest == ".config/nextest.toml"
            })
    }

    pub fn is_empty(&self) -> bool {
        !self.app && !self.guard && !self.devboard && self.crates.is_empty()
    }
}

pub(super) type Step = (&'static str, Vec<String>);

fn owned((name, args): (&'static str, &[&str])) -> Step {
    (name, args.iter().map(ToString::to_string).collect())
}

fn of_crate(step: (&'static str, &[&str]), dir: &str) -> Step {
    let (name, mut words) = owned(step);
    let manifest = format!("{dir}/Cargo.toml");
    words.splice(1..1, ["--manifest-path".to_string(), manifest]);
    (name, words)
}

fn crate_test(name: &'static str, dir: &str) -> Step {
    let manifest = format!("{dir}/Cargo.toml");
    let words = [
        "nextest",
        "run",
        "--no-fail-fast",
        "--manifest-path",
        &manifest,
    ];
    owned((name, &words))
}

fn shell_word(word: &str) -> String {
    let plain = |c: char| c.is_ascii_alphanumeric() || "-_=./".contains(c);
    if word.chars().all(plain) {
        word.to_string()
    } else {
        format!("'{word}'")
    }
}

fn dir_has_doctests(dir: &Path, in_src: bool) -> bool {
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        if path.is_dir() {
            if name == "target" {
                continue;
            }
            if dir_has_doctests(&path, in_src || name == "src") {
                return true;
            }
        } else if in_src
            && path.extension().is_some_and(|ext| ext == "rs")
            && fs::read_to_string(&path).is_ok_and(|text| {
                text.lines().any(|line| {
                    let trimmed = line.trim_start();
                    (trimmed.starts_with("///") || trimmed.starts_with("//!"))
                        && trimmed.contains("```")
                })
            })
        {
            return true;
        }
    }
    false
}

pub(super) fn phases(checks: &Checks, packages: &Packages, doctests: bool) -> [Vec<Step>; 3] {
    let (mut fmt, mut quick, mut slow) = (vec![], vec![], vec![]);
    if checks.app {
        fmt.push(owned(FMT));
        quick.push(owned(CLIPPY));
        quick.push((Lints::DEV_STEP, packages.dev_clippy()));
    }
    for dir in &checks.crates {
        fmt.push(of_crate(FMT, dir));
        quick.push(of_crate(CLIPPY, dir));
    }
    if checks.app || checks.guard {
        quick.push(("guard test", packages.guard_test(GUARD_TESTS)));
        quick.push(("guard test", RULES_ARGS.map(String::from).to_vec()));
    }
    if checks.app {
        slow.push(("test", packages.app_test(&checks.touched)));
        slow.push(("dev test", packages.dev_test()));
        if doctests {
            slow.push(owned(DOCTEST));
        }
    }
    let small = checks.crates.iter().filter(|dir| **dir != BOARD_CRATE);
    slow.extend(small.map(|dir| crate_test("crate test", dir)));
    if checks.devboard {
        slow.push(crate_test("devboard test", BOARD_CRATE));
    }
    [fmt, quick, slow]
}

pub struct Cargo<'a> {
    pub root: &'a Path,
    pub log: &'a Path,
    pub program: &'a Path,
}

impl Cargo<'_> {
    pub const RUST_VERSION: &'static str = "1.99.1";

    pub fn has_doctests(root: &Path) -> bool {
        dir_has_doctests(&root.join("crates"), false)
    }

    pub fn cloud_steps() -> Vec<String> {
        phases(&Checks::of_changed(None), &Packages::default(), false)
            .into_iter()
            .flatten()
            .map(|(_, args)| {
                let mut words: Vec<String> = args
                    .iter()
                    .filter(|arg| *arg != "--message-format=json")
                    .map(|arg| shell_word(arg))
                    .collect();
                if args.first().is_some_and(|word| word == "clippy") {
                    words.extend(CLOUD_CLIPPY.map(String::from));
                }
                format!("cargo {}", words.join(" "))
            })
            .collect()
    }

    pub fn is_rust(path: &str) -> bool {
        RUST.is_match(path)
    }

    pub fn is_devboard_source(path: &str) -> bool {
        path.starts_with("dev/") && Path::new(path).extension().is_some_and(|e| e == "rs")
    }

    pub fn ran_of(log: &str) -> Option<u64> {
        static RAN: LazyLock<&'static Regex> =
            LazyLock::new(|| lazy_regex::regex!(r"(\d{1,9}) tests? run:"));
        RAN.captures(log).and_then(|found| found[1].parse().ok())
    }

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

    pub fn alone_of(name: &str) -> String {
        let package = name.split("::").next();
        let manifest = PACKAGES
            .iter()
            .zip(CRATES)
            .find(|(known, _)| Some(**known) == package)
            .map(|(_, dir)| format!(" --manifest-path {dir}/Cargo.toml"))
            .unwrap_or_default();
        format!(
            "cargo nextest run{manifest} -E '{}'",
            Self::nextest_filter(name)
        )
    }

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
                .or_else(|| (n + 1..end).find(|k| lines[*k].trim() == "stderr ───"))
                .and_then(|at| {
                    lines[at + 1..end]
                        .iter()
                        .map(|l| l.trim())
                        .find(|l| !l.is_empty())
                })
                .unwrap_or("");
            match errors.iter_mut().find(|known| known.0 == name) {
                Some(known) if !error.is_empty() => known.1 = error.to_string(),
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

    pub fn check(
        w: &dyn ShipWorld,
        clock: &dyn Clock,
        release: &dyn ShipRelease,
        sha: &str,
    ) -> Option<(Vec<String>, String)> {
        let checks = Checks::of_changed(w.changed(sha).as_deref());
        if checks.is_empty() {
            return Some((vec![], String::new()));
        }
        let build = short(sha);
        if !w.fix_tree(sha) {
            release.say(&format!(
                "  the fix folder could not be put at {build} for cargo: stopping"
            ));
            return None;
        }
        let log = w.log_of("cargo", sha);
        let bad = loop {
            release.say(&format!("  {build} runs cargo"));
            let bad = w.cargo(sha, &log, &checks, Steps::All);
            if !Self::no_room(&bad) {
                break bad;
            }
            wait_for_room(clock, release, sha);
        };
        if bad.first().is_some_and(|step| step == CARGO_MISSING) {
            release.say(&format!("  cargo is not installed for {build}: stopping"));
            return None;
        }
        if bad.is_empty() {
            release.say(&format!("  {build} passes cargo"));
            return Some((vec![], String::new()));
        }
        release.say(&format!("  {build} fails cargo: {}", bad.join("; ")));
        Some((bad, log))
    }

    pub fn no_room(bad: &[String]) -> bool {
        bad.iter().any(|step| step == DISK_FULL)
    }

    pub fn rust_root(folder: &Path) -> PathBuf {
        let toml = fs::read_to_string(folder.join("Cargo.toml")).unwrap_or_default();
        if toml.lines().any(|line| line.starts_with("[workspace]")) {
            folder.to_path_buf()
        } else {
            folder.join("rust")
        }
    }

    pub fn home() -> PathBuf {
        std::env::var_os("CARGO_HOME")
            .filter(|dir| !dir.is_empty())
            .map_or_else(
                || PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".cargo"),
                PathBuf::from,
            )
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

    fn stopped(part: &str) -> bool {
        part.contains(STOPPED) || part.contains(LOST)
    }

    pub fn run(
        &self,
        checks: &Checks,
        around: &mut Around,
        on_flakes: &mut dyn FnMut(&[String]),
    ) -> Vec<String> {
        self.run_only(Steps::All, checks, around, on_flakes)
    }

    pub fn run_only(
        &self,
        steps: Steps,
        checks: &Checks,
        around: &mut Around,
        on_flakes: &mut dyn FnMut(&[String]),
    ) -> Vec<String> {
        let doctests = Self::has_doctests(self.root);
        let all = phases(checks, &Packages::read(self.root), doctests);
        let phases = steps.of(all);
        let log = self.log.file_name().and_then(OsStr::to_str);
        let span = tracing::info_span!(
            "cargo",
            log = log.unwrap_or_default(),
            result = tracing::field::Empty,
            failed = tracing::field::Empty,
        );
        let bad = span.in_scope(|| self.phases(&phases, around, on_flakes));
        let result = match bad.first() {
            None => "pass",
            Some(step) if step == CARGO_MISSING => "missing",
            Some(_) => "fail",
        };
        span.record("result", result);
        span.record("failed", bad.len());
        bad
    }

    fn phases(
        &self,
        [fmt, quick, slow]: &[Vec<Step>; 3],
        around: &mut Around,
        on_flakes: &mut dyn FnMut(&[String]),
    ) -> Vec<String> {
        let _ = self.log.parent().map(fs::create_dir_all);
        if let Err(why) = fs::write(self.log, "") {
            Process::give_up(&format!("{}: {why}", self.log.display()));
        }
        if !self.program.exists() {
            Self::add(
                self.log,
                &format!("{}: not found\n", self.program.display()),
            );
            return vec![CARGO_MISSING.to_string()];
        }
        let unformatted = self.all_failing(fmt, on_flakes);
        if !unformatted.is_empty() {
            return unformatted;
        }
        around(&mut || {
            let bad = self.all_failing(quick, on_flakes);
            if bad.is_empty() {
                self.all_failing(slow, on_flakes)
            } else {
                bad
            }
        })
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

    fn gate(&self, args: &[String]) -> (i32, String) {
        let into = PathBuf::from(format!("{}.lints", self.log.display()));
        let (status, why) = self.spawn(args, &into, true);
        let output = fs::read_to_string(&into).unwrap_or_default();
        let _ = fs::remove_file(&into);
        let bad = Lints::verdict(&output, status == 0);
        for line in &bad {
            Self::add(self.log, &format!("{line}\n"));
        }
        (i32::from(!bad.is_empty()), why)
    }

    fn rerun_alone(&self, tests: &[String], extra: &[String]) -> Vec<String> {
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
        if self.spawn(&rerun_words(&filter, extra), &again, true).0 == 0 {
            return vec![];
        }
        let said = fs::read_to_string(&again).unwrap_or_default();
        if DiskFull::in_log(&said) {
            return vec![DISK_FULL.to_string()];
        }
        let still = Self::failed_tests(&said);
        if still.is_empty() {
            tests.to_vec()
        } else {
            still
        }
    }

    fn step(&self, name: &str, args: &[String]) -> Vec<String> {
        Self::add(
            self.log,
            &format!(
                "$ cargo {} ({})\n",
                args.join(" "),
                jiff::Zoned::now().strftime("%H:%M:%S")
            ),
        );
        let before =
            fs::metadata(self.log).map_or(0, |m| usize::try_from(m.len()).unwrap_or(usize::MAX));
        let began = Instant::now();
        let (status, why) = if args.first().is_some_and(|word| word == Lints::STEP) {
            self.gate(args)
        } else {
            self.spawn(args, self.log, false)
        };
        Self::add(
            self.log,
            &format!(
                "{}\n",
                Self::took(Whole::unsigned(began.elapsed().as_secs_f64().round()))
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
        if DiskFull::in_log(part) {
            return vec![DISK_FULL.to_string()];
        }
        if Self::stopped(part) {
            return vec![name.to_string(), STOPPED.to_string()];
        }
        std::iter::once(name.to_string())
            .chain(Self::failed_tests(part))
            .collect()
    }

    fn all_failing(&self, steps: &[Step], on_flakes: &mut dyn FnMut(&[String])) -> Vec<String> {
        for (name, args) in steps {
            let mut bad = self.step(name, args);
            if bad.get(1).is_some_and(|t| t == STOPPED) {
                bad = self.step(name, args);
                if bad.get(1).is_some_and(|t| t == STOPPED) {
                    bad.truncate(1);
                }
            }
            if let Some(extra) = rerun_extra(&bad, args) {
                bad = self.without_flakes(&bad, extra, on_flakes);
            }
            if Self::no_room(&bad) {
                return vec![DISK_FULL.to_string()];
            }
            if let Some(named) = Self::named(&bad) {
                return vec![named];
            }
        }
        vec![]
    }

    fn without_flakes(
        &self,
        bad: &[String],
        extra: &[String],
        on_flakes: &mut dyn FnMut(&[String]),
    ) -> Vec<String> {
        let still = self.rerun_alone(&bad[1..], extra);
        if Self::no_room(&still) {
            return still;
        }
        let flakes: Vec<String> = bad[1..]
            .iter()
            .filter(|t| !still.contains(t))
            .cloned()
            .collect();
        if !flakes.is_empty() {
            on_flakes(&self.with_errors(&flakes));
        }
        if still.is_empty() {
            vec![]
        } else {
            std::iter::once(bad[0].clone()).chain(still).collect()
        }
    }

    fn with_errors(&self, tests: &[String]) -> Vec<String> {
        let log = std::fs::read(self.log).unwrap_or_default();
        let errors = Self::nextest_failures(&String::from_utf8_lossy(&log));
        tests
            .iter()
            .map(|test| {
                let head = format!("FAIL {}: ", test.replacen(' ', "::", 1));
                errors
                    .iter()
                    .find(|line| line.starts_with(&head))
                    .cloned()
                    .unwrap_or_else(|| format!("{head}(no error line)"))
            })
            .collect()
    }

    fn named(bad: &[String]) -> Option<String> {
        let (step, tests) = bad.split_first()?;
        Some(if tests.is_empty() {
            step.clone()
        } else {
            format!("{step}: {}", tests.join(", "))
        })
    }
}

fn rerun_extra<'a>(bad: &[String], args: &'a [String]) -> Option<&'a [String]> {
    let tests = args.first().is_some_and(|word| word == "nextest");
    (tests && bad.len() > 1).then(|| {
        args.windows(2)
            .find(|pair| ["--features", "--manifest-path"].contains(&pair[0].as_str()))
            .unwrap_or_default()
    })
}

fn rerun_words(filter: &[String], extra: &[String]) -> Vec<String> {
    let mut words: Vec<String> = ["nextest", "run", "--no-fail-fast", "--test-threads", JOBS]
        .map(String::from)
        .to_vec();
    words.extend_from_slice(extra);
    words.extend(["-E".to_string(), filter.join(" | ")]);
    words
}
