// The four git hooks, in Rust: one program, dev-git-hook (src/bin/dev-git-hook.rs), linked as commit-msg, pre-commit, pre-push and
// post-merge in state/git-hooks/ by `prw-dev run git-hooks` (prw-dev run setup githooks); core.hooksPath names that folder, so
// every worktree of the clone runs the main clone's program. Git skips a hook that is not there without a word, so
// `install` refuses while the program is not built.
use crate::cmds::devhome::DevHome;
use crate::cmds::strings::Strings;
use crate::decisionswriting::DecisionsWriting;
use crate::error::IoAt;
use crate::program::Program;
use crate::reader::procs;
use crate::Error;
use std::io::Read;
use std::os::unix::fs::symlink;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

const HOOKS: [&str; 4] = ["commit-msg", "pre-commit", "pre-push", "post-merge"];
const PROGRAM: &str = "board-window/target/release/dev-git-hook";

/// Whether a line is an AI attribution: a Co-Authored-By trailer, Claude Code's session link or its "Generated with" line
fn is_attribution(line: &str) -> bool {
    let low = line.to_lowercase();
    low.starts_with("co-authored-by:")
        || low.starts_with("claude-session:")
        || low.contains("generated with claude code")
        || low.contains("generated with [claude code")
}

/// The git hooks of the clone: what each one does, and the links that install them
pub struct GitHooks;

impl GitHooks {
    /// A commit message without its attribution lines (the maintainer, 2026-10-15: "no co-authored plz") and without the blank
    /// lines left at its end; each line ends in a newline
    pub fn strip_attribution(message: &str) -> String {
        let mut kept: Vec<&str> = message.lines().filter(|l| !is_attribution(l)).collect();
        while kept.last().is_some_and(|l| l.trim().is_empty()) {
            kept.pop();
        }
        kept.iter().map(|l| format!("{l}\n")).collect()
    }

    /// commit-msg: the message file is written whole beside itself, then moved over it
    pub fn commit_msg(file: &Path) -> i32 {
        let done = std::fs::read_to_string(file).and_then(|text| {
            let beside = PathBuf::from(format!("{}.strip", file.display()));
            std::fs::write(&beside, Self::strip_attribution(&text))?;
            std::fs::rename(&beside, file)
        });
        match done {
            Ok(()) => 0,
            Err(e) => {
                eprintln!("commit-msg: {}: {e}", file.display());
                1
            }
        }
    }

    /// pre-commit: the DECISIONS.md lines it adds pass `prw writing check` (decisionswriting.rs; 2026-11-14: "Queue the commit check"); no personal or company strings in a commit (the strings command: ~/.pr-watch-dev/strings.txt), so a commit to
    /// dev/, its notes or its memory is refused at once, naming the file and the line. The branch named queue is left alone: its old
    /// items name company repos, and the check only ever scanned main's tree (2026-11-17; queue-add scrubs each new item itself)
    pub fn pre_commit() -> i32 {
        if git_out(&["rev-parse", "--abbrev-ref", "HEAD"]).as_deref() == Some("queue") {
            return 0;
        }
        let Ok(root) = Command::new("git")
            .args(["rev-parse", "--show-toplevel"])
            .output()
        else {
            return 0;
        };
        if !root.status.success() {
            return 0;
        }
        let root = PathBuf::from(String::from_utf8_lossy(&root.stdout).trim());
        let (passed, said) = Strings::here().check(&root, true);
        if !passed {
            println!("{}", said.trim_end_matches('\n'));
            eprintln!("Commit refused: personal or company strings above (prw-dev run strings).");
            return 1;
        }
        if !formatted(&root) {
            eprintln!("Commit refused: staged Rust files are not formatted (cargo fmt).");
            return 1;
        }
        let git_dir = git_out(&["rev-parse", "--absolute-git-dir"])
            .map(PathBuf::from)
            .unwrap_or_else(|| root.join(".git"));
        let flagged = DecisionsWriting::flagged(&root, &git_dir);
        if flagged.is_empty() {
            return 0;
        }
        println!("{flagged}");
        eprintln!("Commit refused: the DECISIONS.md lines you add break the writing rules (prw writing check; skill writing-std).");
        1
    }

    /// pre-push: a push to main by hand waits while the ship lock is held, so a release cut is not lost to a moved main
    /// (2026-11-06: v1.306.0 failed after four pushes by hand). It says once what it waits for, and goes on when the lock is
    /// gone or its holder is dead. The holder's own pushes (its pid is an ancestor of this hook) pass at once, and so does a
    /// push to any other branch. SHIP_LOCK_LOOK: seconds between looks (5)
    pub fn pre_push(stdin: &str) -> i32 {
        if !pushes_main(stdin) {
            return 0;
        }
        let lock = ship_lock();
        let look = std::env::var("SHIP_LOCK_LOOK")
            .ok()
            .and_then(|v| v.parse::<f64>().ok())
            .unwrap_or(5.0);
        let mut told = false;
        while lock.is_dir() {
            let mut pid = pid_of(&lock);
            if pid.is_empty() {
                std::thread::sleep(Duration::from_secs(1)); // just made: its pid comes a moment later
                pid = pid_of(&lock);
            }
            if !pid.is_empty() {
                let alive = pid
                    .parse::<i32>()
                    .is_ok_and(|n| unsafe { libc::kill(n, 0) } == 0);
                if !alive || ancestor(&pid) {
                    return 0; // its holder is gone, or this is the holder's own push
                }
            }
            if !told {
                let note = std::fs::read_to_string(lock.join("for")).unwrap_or_default();
                eprintln!(
                    "Push to main waits for {}",
                    waits_for(note.trim_end_matches('\n'), &pid)
                );
                told = true;
            }
            std::thread::sleep(Duration::from_secs_f64(look.max(0.0)));
        }
        0
    }

    /// post-merge: the "Live after prw-dev run setup <parts>" lines of the commits ORIG_HEAD..HEAD start `prw-dev run live-after <sha>
    /// <parts>` of the main checkout, detached (the merge does not wait), its output appended to dev/state/live-after.log. A pull
    /// that names no part but changed dev/board-window starts it too, with no part: the program is built, so a tmux line or a
    /// hook that names it runs main's code. core.hooksPath is shared by every worktree, so a worktree (its git dir is not the
    /// common one) runs nothing. The exit status is always 0: the merge is done
    pub fn post_merge() -> i32 {
        let Some(dir) = git_out(&["rev-parse", "--path-format=absolute", "--git-dir"]) else {
            return 0;
        };
        let Some(common) = git_out(&["rev-parse", "--path-format=absolute", "--git-common-dir"])
        else {
            return 0;
        };
        if std::fs::canonicalize(&dir).ok() != std::fs::canonicalize(&common).ok() {
            return 0;
        }
        let Some(messages) = git_out(&["log", "--reverse", "--format=%B", "ORIG_HEAD..HEAD"])
        else {
            return 0;
        };
        let parts = live_after_parts(&messages);
        let window_changed = || {
            Command::new("git")
                .args([
                    "diff",
                    "--quiet",
                    "ORIG_HEAD",
                    "HEAD",
                    "--",
                    "dev/board-window",
                ])
                .status()
                .is_ok_and(|s| s.code() == Some(1))
        };
        if parts.is_empty() && !window_changed() {
            return 0;
        }
        let tools = Path::new(&common)
            .parent()
            .unwrap_or(Path::new("/"))
            .join("dev");
        let log = DevHome::of(&tools).join("state/live-after.log");
        let sha = git_out(&["rev-parse", "--short", "HEAD"]).unwrap_or_default();
        let started = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log)
            .and_then(|out| {
                let err = out.try_clone()?;
                Program::part(&tools) // its own folder named, whatever the pull's caller names
                    .args(["live-after", &sha])
                    .args(&parts)
                    .stdin(std::process::Stdio::null())
                    .stdout(out)
                    .stderr(err)
                    .process_group(0)
                    .spawn()
            });
        let what = if parts.is_empty() {
            "building prw-dev".to_string()
        } else {
            format!("running prw-dev run setup {}", parts.join(" "))
        };
        match started {
            Ok(_) => println!("live-after: {what} ({sha}), output in {}", log.display()),
            Err(e) => eprintln!("live-after: {what} not started: {e}"),
        }
        0
    }

    /// `prw-dev run live-after <sha> [part]...`, what post-merge starts: the program built from the code just pulled (cargo's
    /// words when that fails), then the new program's `setup <parts>`; with no part, the build alone. The exit status: setup's,
    /// 1 when the build failed, 0 with no part
    pub fn live_after(tools: &Path, args: &[String]) -> i32 {
        let (sha, parts) = args
            .split_first()
            .map_or(("", &[][..]), |(sha, parts)| (sha.as_str(), parts));
        let then = if parts.is_empty() {
            String::new()
        } else {
            format!(", then prw-dev run setup {}", parts.join(" "))
        };
        println!("== {} {sha}: build{then} ==", crate::run::now_iso());
        if let Err(said) = crate::cmds::restart::Relaunch::build(tools) {
            eprintln!("{said}");
            return 1;
        }
        if parts.is_empty() {
            return 0;
        }
        crate::program::Program::part(tools)
            .arg("setup")
            .args(parts)
            .status()
            .ok()
            .and_then(|status| status.code())
            .unwrap_or(1)
    }

    /// The program, by the name it is called with (its link's name): the exit status
    pub fn main(argv0: &str, args: &[String]) -> i32 {
        let name = Path::new(argv0)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("");
        match (name, args.first()) {
            ("commit-msg", Some(file)) => Self::commit_msg(Path::new(file)),
            ("pre-commit", _) => Self::pre_commit(),
            ("post-merge", _) => Self::post_merge(),
            ("pre-push", _) => {
                let mut stdin = String::new();
                let _ = std::io::stdin().read_to_string(&mut stdin);
                Self::pre_push(&stdin)
            }
            _ => {
                eprintln!("usage: commit-msg <message file> | pre-commit | pre-push | post-merge (the name this program is linked as)");
                2
            }
        }
    }

    /// `prw-dev run git-hooks`: the links of state/git-hooks, then the clone's core.hooksPath at that folder. Says what
    /// changed, or that nothing did
    pub fn install(tools: &Path) -> Result<String, Error> {
        let tools = std::path::absolute(tools)?;
        if !tools.join("../.git").is_dir() {
            return Err(Error::Refused(format!("{} is not a clone's own folder (its .git is no folder): run it in the clone, not a worktree", tools.join("..").display())));
        }
        let program = tools.join(PROGRAM);
        if !program.is_file() {
            return Err(Error::Refused(
                "dev-git-hook not built: prw-dev run setup board first".into(),
            ));
        }
        let folder = DevHome::of(&tools).join("state/git-hooks");
        std::fs::create_dir_all(&folder).at(folder.display().to_string())?;
        let mut changed = Vec::new();
        for name in HOOKS {
            if link(&program, &folder.join(name))? {
                changed.push(format!("linked {name}"));
            }
        }
        let repo = tools.join("..");
        let current = Command::new("git")
            .arg("-C")
            .arg(&repo)
            .args(["config", "core.hooksPath"])
            .output()
            .at("git")?;
        if String::from_utf8_lossy(&current.stdout).trim() != folder.to_string_lossy() {
            let set = Command::new("git")
                .arg("-C")
                .arg(&repo)
                .args(["config", "core.hooksPath"])
                .arg(&folder)
                .status()
                .at("git")?;
            if !set.success() {
                return Err(Error::Failed("git config core.hooksPath failed".into()));
            }
            changed.push(format!("core.hooksPath set to {}", folder.display()));
        }
        Ok(if changed.is_empty() {
            "git hooks: nothing changed".into()
        } else {
            format!("git hooks: {}", changed.join(", "))
        })
    }
}

/// Whether the pushed refs (git's stdin: local ref, local sha, remote ref, remote sha, a line each) include main
fn formatted(root: &Path) -> bool {
    let staged = git_out(&[
        "diff",
        "--cached",
        "--name-only",
        "--diff-filter=ACMR",
        "--",
        "*.rs",
    ])
    .unwrap_or_default();
    let files: Vec<PathBuf> = staged
        .lines()
        .filter(|f| !f.starts_with("dev/"))
        .map(|f| root.join(f))
        .collect();
    if files.is_empty() {
        return true;
    }
    let home = std::env::var("HOME").unwrap_or_default();
    let cargo_bin = PathBuf::from(home).join(".cargo/bin/rustfmt");
    let rustfmt = if cargo_bin.is_file() {
        cargo_bin
    } else {
        PathBuf::from("rustfmt")
    };
    let out = Command::new(rustfmt)
        .args(["--check", "--edition", "2021"])
        .args(&files)
        .output();
    match out {
        Ok(o) if o.status.code() == Some(1) => {
            print!("{}", String::from_utf8_lossy(&o.stdout));
            false
        }
        _ => true,
    }
}

fn pushes_main(stdin: &str) -> bool {
    stdin
        .lines()
        .any(|l| l.split_whitespace().nth(2) == Some("refs/heads/main"))
}

/// What a push waits for: the lock's note "A: B" gives "A's B", else the holder's pid
fn waits_for(note: &str, pid: &str) -> String {
    match note.split_once(": ") {
        Some((who, what)) => format!("{who}'s {what}"),
        None => format!("the ship lock's holder (pid {pid})"),
    }
}

/// The ship lock's folder: SHIP_LOCK (the tests), else dev/state/.ship.lock of the clone this worktree belongs to
fn ship_lock() -> PathBuf {
    if let Some(lock) = std::env::var_os("SHIP_LOCK") {
        return PathBuf::from(lock);
    }
    let common = Command::new("git")
        .args(["rev-parse", "--path-format=absolute", "--git-common-dir"])
        .output()
        .ok();
    let common = common
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();
    DevHome::of(PathBuf::from(common).join("../dev")).join("state/.ship.lock")
}

/// Whether `pid` is this process or one above it (ps's table once, 50 steps at most; ps failed: no)
fn ancestor(pid: &str) -> bool {
    let Ok(table) = procs::ps() else { return false };
    let mut at = std::process::id().to_string();
    for _ in 0..50 {
        if at == pid {
            return true;
        }
        match table.iter().find(|p| p.pid == at) {
            Some(p) if p.ppid.parse::<u32>().is_ok_and(|n| n > 1) => at = p.ppid.clone(),
            _ => return false,
        }
    }
    false
}

fn pid_of(lock: &Path) -> String {
    std::fs::read_to_string(lock.join("pid"))
        .unwrap_or_default()
        .trim()
        .to_string()
}

/// The parts a pulled commit asks to run: the words after "Live after prw-dev run setup" at a line's start or right after a
/// sentence end (". ", "! ", "? "), up to the first word that is no part name or ends a sentence ("board githooks. Until it
/// runs..." gives board and githooks). A mention in the middle of a sentence ("see Live after ...") is no mark.
fn live_after_parts(message: &str) -> Vec<String> {
    const MARK: &str = "Live after prw-dev run setup ";
    let mut parts: Vec<String> = Vec::new();
    let marked = message.match_indices(MARK).filter(|(at, _)| {
        let before = &message[..*at];
        before.is_empty()
            || before.ends_with('\n')
            || [". ", "! ", "? "].iter().any(|end| before.ends_with(end))
    });
    for (at, _) in marked {
        let rest = message[at + MARK.len()..]
            .lines()
            .next()
            .unwrap_or_default();
        for word in rest.split_whitespace() {
            let name = word.trim_end_matches(['.', ',', ';', ':']);
            let is_part = name.starts_with(|c: char| c.is_ascii_lowercase())
                && name
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_');
            if !is_part {
                break;
            }
            if !parts.iter().any(|p| p == name) {
                parts.push(name.to_string());
            }
            if name != word {
                break;
            }
        }
    }
    parts
}

fn git_out(args: &[&str]) -> Option<String> {
    let out = Command::new("git")
        .args(args)
        .output()
        .ok()
        .filter(|o| o.status.success())?;
    Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// One link made to point at the program; whether it changed
fn link(program: &Path, at: &Path) -> Result<bool, Error> {
    if std::fs::read_link(at).is_ok_and(|t| t == program) {
        return Ok(false);
    }
    let _ = std::fs::remove_file(at);
    symlink(program, at).at(at.display().to_string())?;
    Ok(true)
}

#[cfg(test)]
#[path = "tests/githooks.rs"]
mod tests;
