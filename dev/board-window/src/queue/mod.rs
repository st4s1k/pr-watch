// The queue as a folder of item files, in Rust (the twin of what runner/ts/queuedir.mjs and item.mjs did; the dev tools' part 4): the pairs
// (pair.rs), the worktree of branch `queue` and git on it (git.rs), the moves (moves.rs), the verbs that make an item from text
// (text.rs reads the old text; edits.rs: replace, fold, parkinbox; add.rs: a new item and its place), the checks of a new item's text
// (checks.rs, scrub.rs), the inbox (inbox.rs), and the sync of files written by hand (sync.rs). The folder is dev/queue, the
// worktree of a branch of its own; every change is one commit there, pushed at once. Every writer (queuedir, queue-add, the
// groom's verbs) takes the one lock state/queue-folder.lock.d; node only reads the folder now, and its tests still add to it.
pub mod add;
pub mod checks;
pub mod edits;
pub mod git;
pub mod inbox;
pub mod moves;
pub mod pair;
pub mod scrub;
pub mod sync;
pub mod text;
pub mod vip;

use crate::cmds::files;
use crate::reader::lanes::stamp_at;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const BRANCH: &str = "queue";
const REPEAT_SECS: i64 = 12 * 3600; // the same "not queued:" line is not said again for this long

/// The queue folder of one tools folder, and the git it runs there
pub struct Queue {
    pub tools: PathBuf,
    pub repo: PathBuf,
    pub root: PathBuf,
    pub git_bin: PathBuf,
    pub timeout: Duration,
}

impl Queue {
    /// The queue of this tools folder: the clone is PR_WATCH_REPO or the folder around it; git is QUEUE_GIT (a fixed path, not a
    /// search through PATH), and one hung call ends after QUEUE_GIT_TIMEOUT_MS (60 s)
    pub fn at(tools: &Path) -> Queue {
        let env = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty());
        let ms = env("QUEUE_GIT_TIMEOUT_MS").and_then(|v| v.to_str()?.parse::<u64>().ok()).filter(|n| *n > 0).unwrap_or(60000);
        Queue {
            tools: tools.to_path_buf(),
            repo: env("PR_WATCH_REPO").map(PathBuf::from).unwrap_or_else(|| tools.parent().unwrap_or(tools).to_path_buf()),
            root: tools.join(BRANCH),
            git_bin: env("QUEUE_GIT").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/usr/bin/git")),
            timeout: Duration::from_millis(ms),
        }
    }

    /// One line in queue.log, as the runners write theirs
    pub fn say(&self, line: &str) {
        files::say(&self.tools, &format!("queue folder: {line}"));
    }

    /// "not queued: <line>" in queue.log (the line the board's Errors shows), once in 12 hours whatever process says it
    pub fn not_queued(&self, line: &str) {
        let text = format!("  not queued: {line}");
        let log = fs::read_to_string(self.tools.join("state/queue.log")).unwrap_or_default();
        let now = jiff::Timestamp::now().as_second();
        let said = log.lines().rev().take(300).any(|l| {
            l.get(16..).is_some_and(|t| t.trim() == text.trim()) && stamp_at(l).is_some_and(|at| now - at.as_second() < REPEAT_SECS)
        });
        if !said {
            files::say(&self.tools, &text);
        }
    }
}

/// Who made a change: QUEUE_BY (the runner or the groom say so), else by hand
pub fn by() -> String {
    std::env::var("QUEUE_BY").ok().filter(|v| !v.is_empty()).unwrap_or_else(|| "hand".to_string())
}

/// This Mac's time as "YYYY-MM-DD HH:MM"
pub fn now() -> String {
    jiff::Zoned::now().strftime("%Y-%m-%d %H:%M").to_string()
}

/// This Mac's time as "YYYY-MM-DDTHH:MM:SS", as the records of state/ hold a time
pub fn iso_now() -> String {
    jiff::Zoned::now().strftime("%Y-%m-%dT%H:%M:%S").to_string()
}
