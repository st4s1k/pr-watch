// Stop's world, for real (the twin of runner/ts/stopworld.mjs): the processes alive, the runners' Claude sessions (ps), git in the
// build folders and the lock on origin. Git runs through the queue's own runner (a 60 s limit, PR_WATCH_REPO). `keep_work` and
// `free_origin` have a node copy (keepwork.mjs until part 6, originlock.ts's letGo until the fourth slice): change both or neither.
use crate::cmds::files;
use crate::queue::Queue;
use crate::reader::procs::run_of;
use crate::reader::sessions::work_of;
use jiff::Zoned;
use std::path::{Path, PathBuf};
use std::process::Command;

/// What the end of a Stop needs of the world
pub trait Ends {
    /// Whether a process runs by this pid
    fn alive(&self, pid: i32) -> bool;
    /// The runners' Claude sessions still alive (sessions/*.pid); each pid file is gone
    fn sessions(&self) -> Vec<i32>;
    /// What `dir` has uncommitted, on a new branch stopped/<name>-<time>: the branch and whether it worked; none when there is no
    /// folder or nothing to keep
    fn keep_work(&self, dir: &Path, name: &str, why: &str) -> Option<(String, bool)>;
    /// The lock on origin let go (another Mac may build)
    fn free_origin(&self);
    /// A work folder: <the clone's parent, or PR_WATCH_WORK>/<name>
    fn work(&self, name: &str) -> PathBuf;
    /// The time now (the wait can take minutes)
    fn now(&self) -> Zoned;
}

/// The real one, for this tools folder
pub struct RealEnds<'a> {
    pub tools: &'a Path,
}

const REF: &str = "refs/runner/lock";

/// Whether the command is a runner's session ("claude -p " or "agy -p " at its start or after a "/"), and its pid ran at least as
/// long as its file is old (less 2 s): a pid used again later is someone else's
pub fn ours(command: &str, ran_secs: u64, file_age_secs: u64) -> bool {
    let session = ["claude -p ", "agy -p "].iter().any(|word| command.match_indices(word).any(|(at, _)| at == 0 || command[..at].ends_with('/')));
    session && ran_secs + 2 >= file_age_secs
}

/// `file`'s pid still is the runner's session
fn still_ours(file: &Path, pid: i32) -> bool {
    let Some((ran, command)) = run_of(&pid.to_string()) else { return false };
    let age = std::fs::metadata(file).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).map_or(0, |d| d.as_secs());
    ours(&command, ran, age)
}

/// This Mac's name: scutil's LocalHostName; when scutil gives nothing, hostname without .local
fn this_host() -> String {
    let ask = |program: &str, args: &[&str]| {
        Command::new(program).args(args).output().ok().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default()
    };
    let local = ask("scutil", &["--get", "LocalHostName"]);
    if local.is_empty() { ask("hostname", &[]).trim_end_matches(".local").to_string() } else { local }
}

/// What <dir> has uncommitted goes on a new branch stopped/<name>-<time> made at its HEAD, its commit's message opening with
/// <why>; the folder is left clean for the next build. None: no folder, or nothing to keep
pub fn keep_work(q: &Queue, dir: &Path, name: &str, why: &str) -> Option<(String, bool)> {
    if !dir.is_dir() {
        return None;
    }
    let git = |args: &[&str]| q.run(dir, args, "");
    git(&["rebase", "--abort"]); // a rebase settled halfway: its commit stays as it was
    if git(&["status", "--porcelain"]).stdout.trim().is_empty() {
        return None;
    }
    let branch = format!("stopped/{name}-{}", Zoned::now().strftime("%Y%m%d-%H%M%S"));
    let message = format!("{why}: what the session left uncommitted");
    let ok = git(&["add", "-A"]).ok() // first: it settles an unmerged path as it is, markers included
        && git(&["checkout", "-q", "-b", &branch]).ok()
        && git(&["commit", "-q", "--no-verify", "-m", &message]).ok();
    git(&["checkout", "-q", "--detach"]);
    Some((branch, ok))
}

/// The lock on origin: its commit and its host (the message is "<host> <time taken>": every word but the last). None: no lock,
/// or origin not reached
fn lock_of(q: &Queue) -> Option<(String, String)> {
    let git = |args: &[&str]| q.run(&q.repo, args, "");
    let ls = git(&["ls-remote", "origin", REF]);
    if !ls.ok() {
        return None;
    }
    let sha = ls.stdout.split_whitespace().next()?.to_string();
    if !git(&["cat-file", "-e", &sha]).ok() {
        git(&["fetch", "--quiet", "--no-tags", "--no-write-fetch-head", "origin", REF]);
    }
    if !git(&["cat-file", "-e", &sha]).ok() {
        return None; // not reached, or it moved meanwhile
    }
    let log = git(&["log", "-1", "--format=%ct %s", &sha]).stdout;
    let words: Vec<&str> = log.trim().split(' ').skip(1).collect();
    let cut = if words.len() > 1 { words.len() - 1 } else { words.len() };
    Some((sha, words[..cut].join(" ")))
}

/// Stop: this Mac's lock removed from origin (another Mac's is left), and the state file gone. Not reached: it is free after 30
/// minutes all the same
pub fn free_origin(q: &Queue, host: &str) {
    if let Some((sha, _)) = lock_of(q).filter(|(_, owner)| owner == host) {
        q.run(&q.repo, &["push", "--quiet", &format!("--force-with-lease={REF}:{sha}"), "origin", &format!(":{REF}")], "");
    }
    let _ = std::fs::remove_file(q.tools.join("state/origin-lock.json"));
}

impl Ends for RealEnds<'_> {
    fn alive(&self, pid: i32) -> bool {
        files::alive(pid)
    }
    fn sessions(&self) -> Vec<i32> {
        let mut files: Vec<PathBuf> = std::fs::read_dir(self.tools.join("sessions")).map(|d| d.flatten().map(|e| e.path()).collect()).unwrap_or_default();
        files.retain(|f| f.extension().is_some_and(|e| e == "pid"));
        files.sort();
        let mut left = vec![];
        for file in files {
            let pid = std::fs::read_to_string(&file).ok().and_then(|t| t.trim().parse::<i32>().ok());
            if let Some(pid) = pid.filter(|pid| still_ours(&file, *pid)) {
                left.push(pid);
            }
            let _ = std::fs::remove_file(&file);
        }
        left
    }
    fn keep_work(&self, dir: &Path, name: &str, why: &str) -> Option<(String, bool)> {
        keep_work(&Queue::at(self.tools), dir, name, why)
    }
    fn free_origin(&self) {
        free_origin(&Queue::at(self.tools), &this_host());
    }
    fn work(&self, name: &str) -> PathBuf {
        work_of(self.tools).join(name)
    }
    fn now(&self) -> Zoned {
        Zoned::now()
    }
}
