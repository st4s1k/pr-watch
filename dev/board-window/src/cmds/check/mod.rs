// The dev side's check (it was two shell scripts): the settle mod's tests (tests: claude plugin test; the
// plugin folder devboard/ has none, and claude fails a folder with none), the type check (types: tsc -p devboard --noEmit, TypeScript 7), the plugin check of both (plugin: claude
// plugin validate), the Python left (readers: no .py under dev/ but the kept ones of specs/ts-kept.txt, then their unittest
// tests), the board's window (window.rs) and the strings check (strings: tests/strings.sh). All six unless some are named,
// in the order named. Before them, once a day and only when online, tsc is updated to TypeScript's latest release
// (state/.tsc-updated says when it last looked); --no-update never looks. A failed part says so with the end of its
// output. Each test part (tests, readers, window) runs with a temp folder of its own (TMPDIR): a process or a folder it left
// there fails the run, is named, and is stopped or deleted (the maintainer, 2026-10-14: "yes" to ending six runner loops a
// test run had left going for hours, and to this check). A clone has no .claude-plugin/types (Claude Code writes them when
// it loads the plugin): the type check then uses the repo's copy, devboard/plugin-types/.
mod window;

use window::WindowTests;

use super::devsetup::Setup;
use super::files::{age_of, names};
use super::limited;
use crate::ship::leftovers;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime};

pub const ARGS: &str = "[--no-update] [tests] [types] [plugin] [readers] [window] [strings]";
pub const HELP: &str = "the dev side's checks, all six unless some are named: the settle mod's tests, the type check, the plugin check, the Python left, the window's cargo tests and the strings check.\nA test part that leaves a process or a folder in its temp folder fails the run. --no-update: no look at npm for a newer tsc. Exit 0 every part passed, 1 not, 2 a wrong call.";

pub const PARTS: [&str; 6] = ["tests", "types", "plugin", "readers", "window", "strings"]; // the landing reads a failed run's parts by them (toolsland/checkparts.rs)
const OWN_TEMP: [&str; 3] = ["tests", "readers", "window"]; // the test parts: each gets a temp folder of its own
const NODE_CACHE: &str = "node-compile-cache"; // node's own cache, left by a real claude run
const DAY: u64 = 86400; // seconds
const SHOWN: usize = 25; // the lines of a failed part's end
const NEW_PYTHON: &str = "new Python in dev/: write it in Rust (DECISIONS: Rust for everything but UI; the kept ones: specs/ts-kept.txt):";

static KILLED: AtomicBool = AtomicBool::new(false); // SIGTERM or SIGINT came

extern "C" fn killed(_: libc::c_int) {
    KILLED.store(true, Ordering::SeqCst);
}

/// The dev side's check, as one type
pub struct Check;

impl Check {
    /// Whether a signal asked the check to stop
    fn stopped() -> bool {
        KILLED.load(Ordering::SeqCst)
    }

    /// The words of a call: whether tsc is updated first, and the parts to run, in the order named (none named: all). None
    /// when a word is no part
    fn picked(args: &[String]) -> Option<(bool, Vec<&'static str>)> {
        let mut parts = vec![];
        for word in args.iter().filter(|word| *word != "--no-update") {
            parts.push(*PARTS.iter().find(|part| **part == word.as_str())?);
        }
        Some((!args.iter().any(|word| word == "--no-update"), if parts.is_empty() { PARTS.to_vec() } else { parts }))
    }

    /// A part's line, and under a failed one the end of what it said; a failed type check names the TypeScript that raised it
    fn verdict(part: &str, passed: bool, said: &str, typescript: &str) -> String {
        if passed {
            return format!("ok    {part}");
        }
        let lines: Vec<&str> = said.trim_end_matches('\n').split('\n').collect();
        let end: Vec<String> = lines[lines.len().saturating_sub(SHOWN)..].iter().map(|line| format!("      {line}")).collect();
        let by = if part == "types" { format!(" (TypeScript {typescript})") } else { String::new() };
        format!("FAIL  {part}{by}\n{}", end.join("\n"))
    }

    /// A left process's command as the check says it: its program without its path, 200 characters at most
    fn shown(command: &str) -> String {
        let program = command.split(' ').next().unwrap_or("");
        let from = program.rfind('/').map_or(0, |slash| slash + 1);
        command[from..].chars().take(200).collect()
    }

    /// What a part left behind, as lines (none: nothing left): each process's command, then each entry of its temp folder, a
    /// folder with its first 6 entries, which says which test made it
    fn left_lines(part: &str, commands: &[String], entries: &[(String, Vec<String>)]) -> Vec<String> {
        if commands.is_empty() && entries.is_empty() {
            return vec![];
        }
        let process = commands.iter().map(|command| format!("      a process, stopped now: {}", Self::shown(command)));
        let entry = entries.iter().map(|(name, inside)| {
            let first: Vec<&str> = inside.iter().take(6).map(String::as_str).collect();
            format!("      left in its temp folder: {name}{}", if first.is_empty() { String::new() } else { format!(" ({})", first.join(" ")) })
        });
        std::iter::once(format!("FAIL  {part} left behind")).chain(process).chain(entry).collect()
    }

    /// The Python files git lists that are there and are no line of the kept ones
    fn new_python(listed: &str, kept: &str, there: &dyn Fn(&str) -> bool) -> Vec<String> {
        let kept: Vec<&str> = kept.lines().collect();
        listed.lines().filter(|path| !path.is_empty() && there(path) && !kept.contains(path)).map(String::from).collect()
    }

    /// The Claude Code version the repo's copy of the types was written by, from its first line ("... Claude Code 2.1.296.")
    fn types_version(first_line: &str) -> Option<&str> {
        let (_, version) = first_line.strip_suffix('.')?.rsplit_once("Claude Code ")?;
        (version.starts_with(|c: char| c.is_ascii_digit()) && !version.contains(' ')).then_some(version)
    }

    /// One command of a part, run to its end with the part's temp folder (SIGINT or SIGTERM to the check ends it): whether it
    /// passed, and all it said
    fn command(cmd: &mut Command, tmp: Option<&Path>) -> (bool, String) {
        if Self::stopped() {
            return (false, String::new()); // nothing starts after a stop
        }
        if let Some(tmp) = tmp {
            cmd.env("TMPDIR", tmp);
        }
        let ended = limited::run(cmd.stdin(Stdio::null()), Duration::MAX, &Self::stopped, &mut |child| {
            // SAFETY: SIGTERM to the child this call started and still waits for
            unsafe { libc::kill(child.id() as i32, libc::SIGTERM) };
        });
        (ended.status == 0, ended.log)
    }

    /// Each command in turn, until one fails: whether all passed, and all they said
    fn each(commands: Vec<Command>, tmp: Option<&Path>) -> (bool, String) {
        let mut all = String::new();
        for mut cmd in commands {
            let (passed, said) = Self::command(&mut cmd, tmp);
            all += &said;
            if !passed {
                return (false, all);
            }
        }
        (true, all)
    }

    /// The TypeScript that tsc is ("" when there is none)
    fn tsc_version() -> String {
        Setup::output(Command::new("tsc").arg("--version")).and_then(|said| said.split_whitespace().last().map(String::from)).unwrap_or_default()
    }

    /// tsc brought to TypeScript's latest release, at most once a day; offline or a failed install keeps the tsc there is
    fn update_tsc(tools: &Path) {
        let mark = tools.join("state/.tsc-updated");
        if age_of(&mark).is_some_and(|age| age < DAY) {
            return; // it looked within a day
        }
        let Some(latest) = Setup::output(Command::new("npm").args(["view", "typescript", "version", "--fetch-timeout=10000", "--fetch-retries=0"])).filter(|v| !v.is_empty()) else { return };
        let have = Self::tsc_version();
        if latest != have {
            if !Setup::quiet(Command::new("npm").args(["install", "-g", &format!("typescript@{latest}"), "--silent"])) {
                println!("tsc: the update to {latest} failed: {have} stays");
                return; // no mark: the next run tries again
            }
            println!("tsc updated: {} -> {}", if have.is_empty() { "none" } else { &have }, Self::tsc_version());
        }
        let _ = mark.parent().map(fs::create_dir_all);
        let _ = fs::File::options().create(true).append(true).open(&mark).and_then(|file| file.set_modified(SystemTime::now()));
    }

    /// No types from Claude Code here (a clone): the repo's copy, never over what is there
    fn own_types(board: &Path) {
        let (types, copy) = (board.join(".claude-plugin/types"), board.join("plugin-types"));
        if types.join("tsconfig.json").is_file() || !copy.join("tsconfig.json").is_file() {
            return;
        }
        if super::sonarscan::copy_tree(&copy, &types).and_then(|()| fs::write(types.join(".gitignore"), "*\n")).is_err() {
            return;
        }
        let head = fs::read_to_string(types.join("claude-code/index.d.ts")).unwrap_or_default();
        let version = head.lines().next().and_then(Self::types_version).unwrap_or("?");
        println!("      types: none from Claude Code here; the repo's copy, from Claude Code {version}");
    }

    /// The Python left: no .py under dev/ (the files git sees) but the kept ones; then their tests
    fn readers(tools: &Path, tmp: Option<&Path>) -> (bool, String) {
        let listed = Setup::git(tools, &["ls-files", "--cached", "--others", "--exclude-standard", "--full-name", "--", "*.py"]).unwrap_or_default();
        let kept = fs::read_to_string(tools.join("specs/ts-kept.txt")).unwrap_or_default();
        let extra = Self::new_python(&listed, &kept, &|path| tools.join("..").join(path).exists()); // git names them from the repo's top
        if !extra.is_empty() {
            return (false, format!("{NEW_PYTHON}\n{}\n", extra.join("\n")));
        }
        let mut tests = Command::new("/usr/bin/python3");
        tests.args(["-m", "unittest", "discover", "-s"]).arg(tools.join("devboard/tests")).args(["-p", "test_*.py"]);
        Self::command(&mut tests, tmp)
    }

    /// One part, run: whether it passed, and all it said
    fn part(name: &str, tools: &Path, tmp: Option<&Path>) -> (bool, String) {
        let (board, settle) = (tools.join("devboard"), tools.join("settle-mod"));
        let claude = |verb: &str, folder: &Path| {
            let mut cmd = Command::new("claude");
            cmd.args(["plugin", verb]).arg(folder);
            cmd
        };
        match name {
            "tests" => Self::command(&mut claude("test", &settle), tmp), // the plugin folder has no test, and claude fails a folder with none
            "plugin" => Self::each(vec![claude("validate", &board), claude("validate", &settle)], tmp),
            "types" => {
                Self::own_types(&board);
                let mut tsc = Command::new("tsc");
                tsc.arg("-p").arg(&board).arg("--noEmit");
                Self::command(&mut tsc, tmp)
            }
            "readers" => Self::readers(tools, tmp),
            "window" => WindowTests::run(tools, tmp),
            _ => Self::command(&mut Command::new(tools.join("../tests/strings.sh")), tmp), // strings: the check PR Watch's tests run too
        }
    }

    /// What a test part left in its temp folder, said and stopped: whether there was any
    fn left_behind(part: &str, tmp: &Path) -> bool {
        let procs = leftovers::processes();
        let left = leftovers::inside(&procs, &tmp.display().to_string(), std::process::id() as i32);
        let commands: Vec<String> = left.iter().map(|p| p.command.clone()).collect();
        let with_inside = |name: String| {
            let inside = names(&tmp.join(&name));
            (name, inside)
        };
        let entries: Vec<(String, Vec<String>)> = names(tmp).into_iter().filter(|name| name != NODE_CACHE).map(with_inside).collect();
        let lines = Self::left_lines(part, &commands, &entries);
        lines.iter().for_each(|line| println!("{line}"));
        left.iter().for_each(|p| RunFolder::kill(p.pid));
        !lines.is_empty()
    }

    /// `check [--no-update] [part]...`: exit 0 every part passed, 1 one failed or left something behind, 2 a wrong call, 130
    /// stopped by a signal
    pub fn main(tools: &Path, args: &[String]) -> i32 {
        let Some((update, parts)) = Self::picked(args) else {
            eprintln!("usage: prw-dev run check {ARGS}");
            return 2;
        };
        if update {
            Self::update_tsc(tools); // before the checks, never during one
        }
        let temp = Some(std::env::temp_dir()).filter(|dir| dir.is_absolute()).unwrap_or_else(|| PathBuf::from("/tmp")); // an empty TMPDIR is no folder
        let folder = temp.join(format!("devboard-check.{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder); // an old run's, with this pid
        // its real path: the folder as the parts' processes see it (/private/var, not /var)
        let run = match fs::create_dir_all(&folder).and_then(|()| fs::canonicalize(&folder)) {
            Ok(real) => RunFolder(real),
            Err(why) => {
                eprintln!("check: no temp folder {}: {why}", folder.display());
                return 1;
            }
        };
        // SAFETY: the handler only sets a flag
        unsafe {
            libc::signal(libc::SIGTERM, killed as extern "C" fn(libc::c_int) as libc::sighandler_t);
            libc::signal(libc::SIGINT, killed as extern "C" fn(libc::c_int) as libc::sighandler_t);
        }
        let mut failed: Vec<String> = vec![];
        for name in parts {
            let tmp = OWN_TEMP.contains(&name).then(|| run.0.join(name));
            let _ = tmp.as_ref().map(fs::create_dir_all);
            let (passed, said) = Self::part(name, tools, tmp.as_deref());
            if Self::stopped() {
                return 130;
            }
            let typescript = if passed || name != "types" { String::new() } else { Self::tsc_version() };
            println!("{}", Self::verdict(name, passed, &said, &typescript));
            if !passed {
                failed.push(name.to_string());
            }
            if tmp.is_some_and(|tmp| Self::left_behind(name, &tmp)) {
                failed.push(format!("{name}-left-behind"));
            }
        }
        if Self::stopped() {
            return 130; // a stop while the last part's leftovers were read: no verdict
        }
        if failed.is_empty() {
            println!("ALL BOARD CHECKS PASSED (TypeScript {})", Self::tsc_version());
            return 0;
        }
        println!("FAILED: {}", failed.join(" "));
        1
    }
}

/// The run's folder, which holds each test part's temp folder: at the end, Ctrl-C too, what still runs in it is ended and
/// it is deleted
struct RunFolder(PathBuf);

impl RunFolder {
    fn kill(pid: i32) {
        // SAFETY: SIGKILL to a process that runs in, or names, this check's own temp folder
        unsafe { libc::kill(pid, libc::SIGKILL) };
    }
}

impl Drop for RunFolder {
    fn drop(&mut self) {
        let procs = leftovers::processes();
        leftovers::inside(&procs, &self.0.display().to_string(), std::process::id() as i32).iter().for_each(|p| Self::kill(p.pid));
        let _ = fs::remove_dir_all(&self.0);
    }
}
