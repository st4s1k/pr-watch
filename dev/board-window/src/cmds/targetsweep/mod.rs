// `prw-dev run target-sweep <verb>`: cargo's build files deleted once their use is over, so the disk does not fill up (the
// maintainer, 2026-11-10: "make sure things that tend to blow up in size are handled on the spot after usefulness is
// expired"). stamp before a runner's build and used after it: cargo-sweep (a tested tool) deletes what that build did not
// use. drop: an ended worktree's target/ folders. net: the watchdog's, a target/ idle 24 h, or any not in use under 30 GB free.
mod busy;
mod disk;
mod world;

pub use world::{Real, World};

use crate::cmds::devhome::DevHome;
use busy::Busy;
use disk::Disk;

use crate::cmds::files::say;
use crate::error::IoAt;
use crate::Error;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;

const ARGS: &str = "usage: prw-dev run target-sweep stamp <folder> | used <folder> | drop <folder> | drop --hook | net";
pub const NO_SWEEP: &str = "cargo-sweep is not installed: prw-dev run setup rust";
const STAMP: &str = "sweep.timestamp"; // cargo-sweep's own file name
const HOUR: u64 = 3600;
const IDLE: u64 = 24 * HOUR; // the net deletes a target/ untouched this long
const LOW_GB: f64 = 30.0; // under this much free disk the net skips the wait
const GB: u64 = 1_000_000_000;
const GONE: &str = ".gone"; // a target/ renamed before its delete, so a cargo that starts then builds afresh

/// The sweep of cargo's build files, as one type
pub struct TargetSweep;

impl TargetSweep {
    pub fn run(tools: &Path, args: &[String]) -> Result<String, Error> {
        let words: Vec<&str> = args.iter().map(String::as_str).collect();
        match words.as_slice() {
            ["stamp", folder] => Self::stamp(Path::new(folder)),
            ["used", folder] => Self::used(tools, Path::new(folder)),
            ["drop", "--hook"] => Ok(Self::drop_hook(tools)),
            ["drop", folder] => Ok(Self::drop_at(&Real, tools, Path::new(folder))),
            ["net"] => {
                let clone = tools.parent().unwrap_or(tools);
                Ok(Self::net_at(&Real, tools, &[crate::reader::sessions::work_of(tools), clone.join(".claude/worktrees")]))
            }
            _ => Err(Error::Usage(ARGS.into())),
        }
    }

    /// The cargo workspaces of a folder that have built: its own and dev/board-window's
    fn roots(folder: &Path) -> Vec<PathBuf> {
        [folder.to_path_buf(), folder.join("dev/board-window")].into_iter().filter(|r| r.join("Cargo.toml").is_file() && r.join("target").is_dir()).collect()
    }

    /// Every target/ folder a worktree can hold, and one a delete cut off left renamed
    fn targets(folder: &Path) -> Vec<PathBuf> {
        let all = ["target", "dev/board-window/target", "rust/target"].iter().flat_map(|t| [folder.join(t), folder.join(format!("{t}{GONE}"))]);
        all.filter(|t| fs::symlink_metadata(t).is_ok_and(|m| m.is_dir())).collect()
    }

    /// cargo-sweep; none: said on stderr, which the runner's queue.log keeps
    fn sweeper() -> Option<PathBuf> {
        let program = crate::ship::cargo::Cargo::home().join("bin/cargo-sweep");
        let installed = program.is_file();
        if !installed {
            eprintln!("target-sweep: {NO_SWEEP}");
        }
        installed.then_some(program)
    }

    /// `cargo-sweep sweep <how> <path>`, with cargo on its PATH (it asks cargo where the target folder is, so no
    /// CARGO_TARGET_DIR)
    fn sweep(program: &Path, how: &str, path: &Path) -> Result<(), Error> {
        let bin = program.parent().unwrap_or(program);
        let path_env = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap_or_default());
        let out = Command::new(program).args(["sweep", how]).arg(path).env("PATH", path_env).env_remove("CARGO_TARGET_DIR").output().at("cargo-sweep")?;
        if out.status.success() {
            return Ok(());
        }
        let err = String::from_utf8_lossy(&out.stderr);
        Err(Error::Failed(format!("cargo-sweep sweep {how} {}: {}", path.display(), err.lines().last().unwrap_or("failed"))))
    }

    /// Before a build: each build file marked unread, then cargo-sweep's stamp in target/, where git never sees it
    pub fn stamp(folder: &Path) -> Result<String, Error> {
        let Some(program) = Self::sweeper() else { return Ok(String::new()) };
        for root in Self::roots(folder) {
            let target = root.join("target");
            Disk::fingerprints(&target).iter().for_each(|f| Disk::unread(f));
            Self::sweep(&program, "--stamp", &target)?;
        }
        Ok(String::new())
    }

    /// After a build: what it did not read deleted, and the incremental files. No cargo ran since the stamp: nothing deleted
    pub fn used(tools: &Path, folder: &Path) -> Result<String, Error> {
        let Some(program) = Self::sweeper() else { return Ok(String::new()) };
        let mut freed = 0;
        for root in Self::roots(folder) {
            let target = root.join("target");
            let stamp = target.join(STAMP);
            let Ok(at) = fs::metadata(&stamp).and_then(|m| m.modified()) else { continue };
            if !Disk::fingerprints(&target).iter().any(|f| Disk::accessed(f).is_some_and(|read| read > at)) {
                let _ = fs::remove_file(&stamp);
                continue;
            }
            let before = Disk::size(&target);
            let moved = root.join(STAMP); // where --file reads it
            fs::rename(&stamp, &moved).at(stamp.display().to_string())?;
            let swept = Self::sweep(&program, "--file", &root);
            let _ = fs::remove_file(&moved);
            swept?;
            for dir in Disk::incremental(&target) {
                let _ = fs::remove_dir_all(dir);
            }
            freed += before.saturating_sub(Disk::size(&target));
        }
        if freed >= GB {
            say(tools, &format!("target-sweep: {} {} GB freed", folder.display(), Disk::gb(freed)));
        }
        Ok(String::new())
    }

    /// One target/ renamed, then deleted, and its queue.log line with the GB freed and why; one already gone says nothing
    fn delete(tools: &Path, target: &Path, why: &str) -> Option<String> {
        let name = target.file_name()?.to_string_lossy();
        let gone = if name.ends_with(GONE) { target.to_path_buf() } else { target.with_file_name(format!("{name}{GONE}")) };
        if gone != target {
            let _ = fs::remove_dir_all(&gone); // an earlier delete's leftover, ours
            fs::rename(target, &gone).ok()?;   // gone meanwhile: nothing to say
        }
        if !gone.exists() {
            return None; // the leftover a delete above already took
        }
        let size = Disk::size(&gone);
        let line = match fs::remove_dir_all(&gone) {
            Ok(()) => format!("target-sweep: deleted {}, {} GB freed ({why})", target.display(), Disk::gb(size)),
            Err(e) => format!("target-sweep: could not delete {}: {e}", gone.display()),
        };
        say(tools, &line);
        Some(line)
    }

    /// An ended job's worktree: its target/ folders deleted, unless something still works in it
    pub fn drop_at(w: &dyn World, tools: &Path, folder: &Path) -> String {
        let targets = Self::targets(folder);
        if targets.is_empty() || Busy::in_use(w, folder) {
            return String::new();
        }
        targets.iter().filter_map(|t| Self::delete(tools, t, "job ended")).collect::<Vec<_>>().join("\n")
    }

    /// The worktree of the agent the SubagentStop hook's JSON names: <clone>/.claude/worktrees/agent-<id>
    pub fn hook_tree(tools: &Path, json: &str) -> Option<PathBuf> {
        let hook: serde_json::Value = serde_json::from_str(json).ok()?;
        let id = hook["agent_id"].as_str().filter(|id| !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'))?;
        Some(tools.parent().unwrap_or(tools).join(".claude/worktrees").join(format!("agent-{id}")))
    }

    /// The SubagentStop hook. It prints nothing (a hook's words would reach the session); its lines are in queue.log
    fn drop_hook(tools: &Path) -> String {
        let mut text = String::new();
        let _ = std::io::stdin().read_to_string(&mut text);
        if let Some(tree) = Self::hook_tree(tools, &text) {
            Self::drop_at(&Real, tools, &tree);
        }
        String::new()
    }

    /// The watchdog's net, at most hourly while the disk has room: every folder in <places> whose target/ folders are idle
    /// 24 h, or under 30 GB free any, is swept unless in use
    pub fn net_at(w: &dyn World, tools: &Path, places: &[PathBuf]) -> String {
        let now = w.now();
        let free = places.first().map_or(100.0, |p| w.free_gb(p));
        let mark = DevHome::of(&tools).join("state/target-sweep.at");
        let fresh = fs::metadata(&mark).and_then(|m| m.modified()).is_ok_and(|at| now.duration_since(at).map_or(true, |d| d.as_secs() < HOUR));
        if fresh && free >= LOW_GB {
            return String::new();
        }
        let _ = fs::write(&mark, "");
        let mut said = vec![];
        let mut seen: Option<Busy> = None; // ps and lsof once, when the first folder is due
        for folder in places.iter().flat_map(|p| Disk::folders(p)) {
            let targets = Self::targets(&folder);
            if targets.is_empty() {
                continue;
            }
            let why = if free < LOW_GB {
                format!("free disk {free:.0} GB")
            } else {
                let Some(newest) = targets.iter().map(|t| Disk::newest(t)).collect::<Option<Vec<_>>>().and_then(|t| t.into_iter().max()) else { continue };
                let idle = now.duration_since(newest).map_or(0, |d| d.as_secs());
                if idle < IDLE {
                    continue;
                }
                format!("idle {} h", idle / HOUR)
            };
            if !seen.get_or_insert_with(|| Busy::of(w)).holds(&folder) {
                said.extend(targets.iter().filter_map(|t| Self::delete(tools, t, &why)));
            }
        }
        said.join("\n")
    }
}
