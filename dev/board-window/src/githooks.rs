// The three git hooks, in Rust: one program, dev-git-hook (src/bin/dev-git-hook.rs), linked as commit-msg, pre-commit and
// pre-push in state/git-hooks/ by `prw-dev run git-hooks` (dev/setup.sh githooks); core.hooksPath names that folder, so
// every worktree of the clone runs the main clone's program. Git skips a hook that is not there without a word, so
// `install` refuses while the program is not built.
use crate::reader::procs;
use std::io::Read;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

const HOOKS: [&str; 3] = ["commit-msg", "pre-commit", "pre-push"];
const PROGRAM: &str = "board-window/target/release/dev-git-hook";

/// Whether a line is an AI attribution: a Co-Authored-By trailer, Claude Code's session link or its "Generated with" line
fn is_attribution(line: &str) -> bool {
    let low = line.to_lowercase();
    low.starts_with("co-authored-by:") || low.starts_with("claude-session:") || low.contains("generated with claude code") || low.contains("generated with [claude code")
}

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
        std::fs::write(&beside, strip_attribution(&text))?;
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

/// pre-commit: no personal or company strings in a commit (tests/strings.sh, the check PR Watch's tests run), so a commit to
/// dev/, its notes or its memory is refused at once, naming the file and the line
pub fn pre_commit() -> i32 {
    let Ok(root) = Command::new("git").args(["rev-parse", "--show-toplevel"]).output() else { return 0 };
    if !root.status.success() {
        return 0;
    }
    let script = PathBuf::from(String::from_utf8_lossy(&root.stdout).trim()).join("tests/strings.sh");
    if !script.metadata().is_ok_and(|m| m.permissions().mode() & 0o111 != 0) {
        return 0;
    }
    let Ok(ran) = Command::new(&script).arg("--staged").stderr(std::process::Stdio::inherit()).output() else { return 0 };
    if ran.status.success() {
        return 0;
    }
    println!("{}", String::from_utf8_lossy(&ran.stdout).trim_end_matches('\n'));
    eprintln!("Commit refused: personal or company strings above (tests/strings.sh).");
    1
}

/// Whether the pushed refs (git's stdin: local ref, local sha, remote ref, remote sha, a line each) include main
fn pushes_main(stdin: &str) -> bool {
    stdin.lines().any(|l| l.split_whitespace().nth(2) == Some("refs/heads/main"))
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
    let common = Command::new("git").args(["rev-parse", "--path-format=absolute", "--git-common-dir"]).output().ok();
    let common = common.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
    PathBuf::from(common).join("../dev/state/.ship.lock")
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
    std::fs::read_to_string(lock.join("pid")).unwrap_or_default().trim().to_string()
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
    let look = std::env::var("SHIP_LOCK_LOOK").ok().and_then(|v| v.parse::<f64>().ok()).unwrap_or(5.0);
    let mut told = false;
    while lock.is_dir() {
        let mut pid = pid_of(&lock);
        if pid.is_empty() {
            std::thread::sleep(Duration::from_secs(1)); // just made: its pid comes a moment later
            pid = pid_of(&lock);
        }
        if !pid.is_empty() {
            let alive = pid.parse::<i32>().is_ok_and(|n| unsafe { libc::kill(n, 0) } == 0);
            if !alive || ancestor(&pid) {
                return 0; // its holder is gone, or this is the holder's own push
            }
        }
        if !told {
            let note = std::fs::read_to_string(lock.join("for")).unwrap_or_default();
            eprintln!("Push to main waits for {}", waits_for(note.trim_end_matches('\n'), &pid));
            told = true;
        }
        std::thread::sleep(Duration::from_secs_f64(look.max(0.0)));
    }
    0
}

/// The program, by the name it is called with (its link's name): the exit status
pub fn main(argv0: &str, args: &[String]) -> i32 {
    let name = Path::new(argv0).file_name().and_then(|n| n.to_str()).unwrap_or("");
    match (name, args.first()) {
        ("commit-msg", Some(file)) => commit_msg(Path::new(file)),
        ("pre-commit", _) => pre_commit(),
        ("pre-push", _) => {
            let mut stdin = String::new();
            let _ = std::io::stdin().read_to_string(&mut stdin);
            pre_push(&stdin)
        }
        _ => {
            eprintln!("usage: commit-msg <message file> | pre-commit | pre-push (the name this program is linked as)");
            2
        }
    }
}

/// One link made to point at the program; whether it changed
fn link(program: &Path, at: &Path) -> Result<bool, String> {
    if std::fs::read_link(at).is_ok_and(|t| t == program) {
        return Ok(false);
    }
    let _ = std::fs::remove_file(at);
    symlink(program, at).map_err(|e| format!("{}: {e}", at.display()))?;
    Ok(true)
}

/// `prw-dev run git-hooks`: the links of state/git-hooks, then the clone's core.hooksPath at that folder. Says what
/// changed, or that nothing did
pub fn install(tools: &Path) -> Result<String, String> {
    let tools = std::path::absolute(tools).map_err(|e| e.to_string())?;
    if !tools.join("../.git").is_dir() {
        return Err(format!("{} is not a clone's own folder (its .git is no folder): run it in the clone, not a worktree", tools.join("..").display()));
    }
    let program = tools.join(PROGRAM);
    if !program.is_file() {
        return Err("dev-git-hook not built: run dev/setup.sh board first".into());
    }
    let folder = tools.join("state/git-hooks");
    std::fs::create_dir_all(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    let mut changed = Vec::new();
    for name in HOOKS {
        if link(&program, &folder.join(name))? {
            changed.push(format!("linked {name}"));
        }
    }
    let repo = tools.join("..");
    let current = Command::new("git").arg("-C").arg(&repo).args(["config", "core.hooksPath"]).output().map_err(|e| format!("git: {e}"))?;
    if String::from_utf8_lossy(&current.stdout).trim() != folder.to_string_lossy() {
        let set = Command::new("git").arg("-C").arg(&repo).args(["config", "core.hooksPath"]).arg(&folder).status().map_err(|e| format!("git: {e}"))?;
        if !set.success() {
            return Err("git config core.hooksPath failed".into());
        }
        changed.push(format!("core.hooksPath set to {}", folder.display()));
    }
    Ok(if changed.is_empty() { "git hooks: nothing changed".into() } else { format!("git hooks: {}", changed.join(", ")) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attribution_lines_go_in_any_case_and_the_end_is_trimmed() {
        let text = "Subject\n\nBody\n\nco-AUTHORED-by: x\n  \n\u{1F916} Generated with [Claude Code](u)\nGenerated with Claude Code\n\n";
        assert_eq!(strip_attribution(text), "Subject\n\nBody\n");
        assert_eq!(strip_attribution("only\n"), "only\n");
    }

    #[test]
    fn only_a_push_to_main_counts() {
        assert!(pushes_main("refs/heads/x a refs/heads/main b\n"));
        assert!(!pushes_main("refs/heads/x a refs/heads/queue b\nrefs/heads/main a refs/runner/lock b\n"));
    }

    #[test]
    fn a_note_with_a_colon_names_whose_what() {
        assert_eq!(waits_for("the runner: release v1", "9"), "the runner's release v1");
        assert_eq!(waits_for("", "9"), "the ship lock's holder (pid 9)");
    }
}
