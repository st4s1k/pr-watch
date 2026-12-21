pub mod fmt;
mod lints;
mod ticketboard;
pub mod window;

use crate::cmds::devhome::DevHome;
use window::WindowTests;

use super::devsetup::Setup;
use super::files::{age_of, names};
use super::limited;
use super::strings::Strings;
use crate::ship::cargo::{Cargo, Checks};
use crate::ship::hold::{Slot, Step};
use crate::ship::leftovers::Leftovers;
use crate::ship::process::Process;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime};

pub const ARGS: &str = "[--no-update] [tests] [types] [plugin] [readers] [window] [strings]";
pub const HELP: &str = "the dev side's checks, all six unless some are named: the settle mod's tests, the type check, the plugin check, the Python left, the window's cargo tests with the lint gate, and the strings check.\nA test part that leaves a process or a folder in its temp folder fails the run. --no-update: no look at npm for a newer tsc. Exit 0 every part passed, 1 not, 2 a wrong call.";

pub const PARTS: [&str; 6] = ["tests", "types", "plugin", "readers", "window", "strings"];
const OWN_TEMP: [&str; 2] = ["tests", "window"];
const NODE_CACHE: &str = "node-compile-cache";
const DAY: u64 = 86400;
const SHOWN: usize = 25;
const SHOWN_LINE: usize = 200;
const NEW_PYTHON: &str =
    "new Python in dev/: write it in Rust (DECISIONS: Rust for everything but UI):";

static KILLED: AtomicBool = AtomicBool::new(false);
static UNLISTED_SAID: AtomicBool = AtomicBool::new(false);

extern "C" fn killed(_: libc::c_int) {
    KILLED.store(true, Ordering::SeqCst);
}

pub struct Check;

impl Check {
    fn stopped() -> bool {
        KILLED.load(Ordering::SeqCst)
    }

    fn picked(args: &[String]) -> Option<(bool, Vec<&'static str>)> {
        let mut parts = vec![];
        for word in args.iter().filter(|word| *word != "--no-update") {
            parts.push(*PARTS.iter().find(|part| **part == word.as_str())?);
        }
        Some((
            !args.iter().any(|word| word == "--no-update"),
            if parts.is_empty() {
                PARTS.to_vec()
            } else {
                parts
            },
        ))
    }

    fn tail(said: &str) -> Vec<&str> {
        let lines: Vec<&str> = said.trim_end_matches('\n').split('\n').collect();
        lines[lines.len().saturating_sub(SHOWN)..].to_vec()
    }

    fn verdict(part: &str, passed: bool, said: &str, typescript: &str) -> String {
        if passed {
            if said.starts_with("skip  ") {
                return said.to_string();
            }
            return format!("ok    {part}");
        }
        let lines = if part == "window" {
            said.trim_end_matches('\n').split('\n').collect()
        } else {
            Self::tail(said)
        };
        let end: Vec<String> = lines.iter().map(|line| format!("      {line}")).collect();
        let by = if part == "types" {
            format!(" (TypeScript {typescript})")
        } else {
            String::new()
        };
        format!("FAIL  {part}{by}\n{}", end.join("\n"))
    }

    pub fn shown(command: &str) -> String {
        let program = command.split(' ').next().unwrap_or("");
        let from = program.rfind('/').map_or(0, |slash| slash + 1);
        let chars: Vec<char> = command[from..].chars().collect();
        if chars.len() <= SHOWN_LINE {
            return chars.into_iter().collect();
        }
        let head: String = chars[..SHOWN_LINE / 2].iter().collect();
        let end: String = chars[chars.len() - (SHOWN_LINE / 2 - 1)..].iter().collect();
        format!("{head}…{end}")
    }

    fn left_lines(
        part: &str,
        commands: &[String],
        entries: &[(String, Vec<String>)],
    ) -> Vec<String> {
        if commands.is_empty() && entries.is_empty() {
            return vec![];
        }
        let process = commands
            .iter()
            .map(|command| format!("      a process, stopped now: {}", Self::shown(command)));
        let entry = entries.iter().map(|(name, inside)| {
            let first: Vec<&str> = inside.iter().take(6).map(String::as_str).collect();
            format!(
                "      left in its temp folder: {name}{}",
                if first.is_empty() {
                    String::new()
                } else {
                    format!(" ({})", first.join(" "))
                }
            )
        });
        std::iter::once(format!("FAIL  {part} left behind"))
            .chain(process)
            .chain(entry)
            .collect()
    }

    fn new_python(listed: &str, there: &dyn Fn(&str) -> bool) -> Vec<String> {
        listed
            .lines()
            .filter(|path| !path.is_empty() && there(path))
            .map(String::from)
            .collect()
    }

    fn types_version(first_line: &str) -> Option<&str> {
        let (_, version) = first_line.strip_suffix('.')?.rsplit_once("Claude Code ")?;
        (version.starts_with(|c: char| c.is_ascii_digit()) && !version.contains(' '))
            .then_some(version)
    }

    fn command(cmd: &mut Command, tmp: Option<&Path>) -> (bool, String) {
        if Self::stopped() {
            return (false, String::new());
        }
        if let Some(tmp) = tmp {
            cmd.env("TMPDIR", tmp);
        }
        crate::warmseed::WarmSeed::seed_cmd(cmd);
        let ended = limited::run(
            cmd.stdin(Stdio::null()),
            Duration::MAX,
            &Self::stopped,
            &mut |child| {
                unsafe { libc::kill(child.id().cast_signed(), libc::SIGTERM) };
            },
        );
        (ended.status == 0, ended.log)
    }

    fn slot() -> Option<Slot> {
        if Process::holds_slot() {
            return None;
        }
        println!("      window waits for the cargo lock");
        Some(Slot::here(
            &Cargo::slots_in(&Cargo::home())[0],
            &Step {
                who: "a check",
                what: "window tests",
                next: "runs the window tests",
            },
        ))
    }

    fn changed_files(tools: &Path) -> Option<Vec<String>> {
        let Some(listed) = Setup::git(tools, &["diff", "--name-only", "origin/main...HEAD"]) else {
            if !UNLISTED_SAID.swap(true, Ordering::SeqCst) {
                println!("      git could not list the changed files: every step runs");
            }
            return None;
        };
        Some(listed.lines().map(String::from).collect())
    }

    fn changed(tools: &Path, wanted: impl Fn(&str) -> bool) -> bool {
        Self::changed_files(tools).is_none_or(|files| files.iter().any(|path| wanted(path)))
    }

    fn changed_crates(tools: &Path) -> Vec<&'static str> {
        Checks::of_changed(Self::changed_files(tools).as_deref()).crates
    }

    fn tsc_version() -> String {
        Setup::output(Command::new("tsc").arg("--version"))
            .and_then(|said| said.split_whitespace().last().map(String::from))
            .unwrap_or_default()
    }

    fn update_tsc(tools: &Path) {
        let mark = DevHome::of(tools).join("state/.tsc-updated");
        if age_of(&mark).is_some_and(|age| age < DAY) {
            return;
        }
        let Some(latest) = Setup::output(Command::new("npm").args([
            "view",
            "typescript",
            "version",
            "--fetch-timeout=10000",
            "--fetch-retries=0",
        ]))
        .filter(|v| !v.is_empty()) else {
            return;
        };
        let have = Self::tsc_version();
        if latest != have {
            if !Setup::quiet(Command::new("npm").args([
                "install",
                "-g",
                &format!("typescript@{latest}"),
                "--silent",
            ])) {
                println!("tsc: the update to {latest} failed: {have} stays");
                return;
            }
            println!(
                "tsc updated: {} -> {}",
                if have.is_empty() { "none" } else { &have },
                Self::tsc_version()
            );
        }
        let _ = mark.parent().map(fs::create_dir_all);
        let _ = fs::File::options()
            .create(true)
            .append(true)
            .open(&mark)
            .and_then(|file| file.set_modified(SystemTime::now()));
    }

    fn own_types(settle: &Path) {
        let (types, copy) = (
            settle.join(".claude-plugin/types"),
            settle.join("plugin-types"),
        );
        if types.join("tsconfig.json").is_file() || !copy.join("tsconfig.json").is_file() {
            return;
        }
        if super::sonarscan::copy_tree(&copy, &types)
            .and_then(|()| fs::write(types.join(".gitignore"), "*\n"))
            .is_err()
        {
            return;
        }
        let head = fs::read_to_string(types.join("claude-code/index.d.ts")).unwrap_or_default();
        let version = head
            .lines()
            .next()
            .and_then(Self::types_version)
            .unwrap_or("?");
        println!(
            "      types: none from Claude Code here; the repo's copy, from Claude Code {version}"
        );
    }

    fn readers(tools: &Path) -> (bool, String) {
        let listed = Setup::git(
            tools,
            &[
                "ls-files",
                "--cached",
                "--others",
                "--exclude-standard",
                "--full-name",
                "--",
                "*.py",
            ],
        )
        .unwrap_or_default();
        let extra = Self::new_python(&listed, &|path| tools.join("..").join(path).exists());
        if !extra.is_empty() {
            return (false, format!("{NEW_PYTHON}\n{}\n", extra.join("\n")));
        }
        (true, String::new())
    }

    fn part(name: &str, tools: &Path, tmp: Option<&Path>) -> (bool, String) {
        let settle = tools.join("settle-mod");
        match name {
            "tests" | "plugin" => {
                let Ok(program) = prw_core::cli::Cli::Claude.program() else {
                    return (true, format!("skip  {name} (Claude Code is not installed)"));
                };
                let verb = if name == "tests" { "test" } else { "validate" };
                let mut cmd = Command::new(program);
                cmd.args(["plugin", verb]).arg(&settle);
                Self::command(&mut cmd, tmp)
            }
            "types" => {
                Self::own_types(&settle);
                let mut tsc = Command::new("tsc");
                tsc.arg("-p").arg(&settle).arg("--noEmit");
                Self::command(&mut tsc, tmp)
            }
            "readers" => Self::readers(tools),
            "window" => {
                let _slot = Self::slot();
                WindowTests::run(tools, tmp)
            }
            _ => Strings::here().check(&tools.join(".."), false),
        }
    }

    fn left_behind(part: &str, tmp: &Path) -> bool {
        let procs = Leftovers::now();
        let left = procs.inside(&tmp.display().to_string(), std::process::id().cast_signed());
        let commands: Vec<String> = left.iter().map(|p| p.command.clone()).collect();
        let with_inside = |name: String| {
            let inside = names(&tmp.join(&name));
            (name, inside)
        };
        let entries: Vec<(String, Vec<String>)> = names(tmp)
            .into_iter()
            .filter(|name| name != NODE_CACHE)
            .map(with_inside)
            .collect();
        let lines = Self::left_lines(part, &commands, &entries);
        for line in &lines {
            println!("{line}");
        }
        for p in &left {
            RunFolder::kill(p.pid);
        }
        !lines.is_empty()
    }

    pub fn main(tools: &Path, args: &[String]) -> i32 {
        let Some((update, parts)) = Self::picked(args) else {
            eprintln!("usage: prw-dev run check {ARGS}");
            return 2;
        };
        if update {
            Self::update_tsc(tools);
        }
        let temp = Some(std::env::temp_dir())
            .filter(|dir| dir.is_absolute())
            .unwrap_or_else(|| PathBuf::from("/tmp"));
        let folder = temp.join(format!("devboard-check.{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let run = match fs::create_dir_all(&folder).and_then(|()| fs::canonicalize(&folder)) {
            Ok(real) => RunFolder(real),
            Err(why) => {
                eprintln!("check: no temp folder {}: {why}", folder.display());
                return 1;
            }
        };
        unsafe {
            libc::signal(
                libc::SIGTERM,
                killed as extern "C" fn(libc::c_int) as libc::sighandler_t,
            );
            libc::signal(
                libc::SIGINT,
                killed as extern "C" fn(libc::c_int) as libc::sighandler_t,
            );
        }
        let mut failed: Vec<String> = vec![];
        for name in parts {
            let tmp = OWN_TEMP.contains(&name).then(|| run.0.join(name));
            let _ = tmp.as_ref().map(fs::create_dir_all);
            let (passed, said) = Self::part(name, tools, tmp.as_deref());
            if Self::stopped() {
                return 130;
            }
            let typescript = if passed || name != "types" {
                String::new()
            } else {
                Self::tsc_version()
            };
            println!("{}", Self::verdict(name, passed, &said, &typescript));
            if !passed {
                failed.push(name.to_string());
            }
            if tmp.is_some_and(|tmp| Self::left_behind(name, &tmp)) {
                failed.push(format!("{name}-left-behind"));
            }
        }
        if Self::stopped() {
            return 130;
        }
        if failed.is_empty() {
            println!(
                "ALL BOARD CHECKS PASSED (TypeScript {})",
                Self::tsc_version()
            );
            return 0;
        }
        println!("FAILED: {}", failed.join(" "));
        1
    }
}

struct RunFolder(PathBuf);

impl RunFolder {
    fn kill(pid: i32) {
        unsafe { libc::kill(pid, libc::SIGKILL) };
    }
}

impl Drop for RunFolder {
    fn drop(&mut self) {
        let procs = Leftovers::now();
        procs
            .inside(
                &self.0.display().to_string(),
                std::process::id().cast_signed(),
            )
            .iter()
            .for_each(|p| Self::kill(p.pid));
        let _ = fs::remove_dir_all(&self.0);
    }
}
