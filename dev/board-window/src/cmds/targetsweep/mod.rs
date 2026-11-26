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
const STAMP: &str = "sweep.timestamp";
const HOUR: u64 = 3600;
const IDLE: u64 = 24 * HOUR;
const LOW_GB: f64 = 30.0;
const GB: u64 = 1_000_000_000;
const GONE: &str = ".gone";
const TARGETS: [&str; 4] = [
    "target",
    "dev/board-window/target",
    "rust/target",
    "dev/ticketboard/crates/ticketboard/target",
];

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
                Ok(Self::net_at(
                    &Real,
                    tools,
                    &[
                        crate::reader::sessions::work_of(tools),
                        clone.join(".claude/worktrees"),
                    ],
                ))
            }
            _ => Err(Error::Usage(ARGS.into())),
        }
    }

    fn twin(folder: &Path, disk: &Path) -> PathBuf {
        disk.join(folder.file_name().unwrap_or_default())
    }

    fn roots(folder: &Path, disk: &Path) -> Vec<(PathBuf, PathBuf)> {
        let twin = Self::twin(folder, disk);
        let mut found = vec![];
        for (root, built) in [
            (folder.to_path_buf(), twin.clone()),
            (
                folder.join("dev/board-window"),
                twin.join("dev/board-window"),
            ),
        ] {
            if root.join("Cargo.toml").is_file() {
                found.extend(
                    [root.join("target"), built.join("target")]
                        .into_iter()
                        .filter(|t| t.is_dir())
                        .map(|t| (root.clone(), t)),
                );
            }
        }
        found
    }

    fn targets_in(folder: &Path) -> Vec<PathBuf> {
        let all = TARGETS
            .iter()
            .flat_map(|t| [folder.join(t), folder.join(format!("{t}{GONE}"))]);
        all.filter(|t| fs::symlink_metadata(t).is_ok_and(|m| m.is_dir()))
            .collect()
    }

    fn targets(folder: &Path, disk: &Path) -> Vec<PathBuf> {
        let mut all = Self::targets_in(folder);
        all.extend(Self::targets_in(&Self::twin(folder, disk)));
        all
    }

    fn sweeper() -> Option<PathBuf> {
        let program = crate::ship::cargo::Cargo::home().join("bin/cargo-sweep");
        let installed = program.is_file();
        if !installed {
            eprintln!("target-sweep: {NO_SWEEP}");
        }
        installed.then_some(program)
    }

    fn sweep(program: &Path, how: &str, path: &Path, target: &Path) -> Result<(), Error> {
        let bin = program.parent().unwrap_or(program);
        let path_env = format!(
            "{}:{}",
            bin.display(),
            std::env::var("PATH").unwrap_or_default()
        );
        let out = Command::new(program)
            .args(["sweep", how])
            .arg(path)
            .env("PATH", path_env)
            .env("CARGO_TARGET_DIR", target)
            .output()
            .at("cargo-sweep")?;
        if out.status.success() {
            return Ok(());
        }
        let err = String::from_utf8_lossy(&out.stderr);
        Err(Error::Failed(format!(
            "cargo-sweep sweep {how} {}: {}",
            path.display(),
            err.lines().last().unwrap_or("failed")
        )))
    }

    pub fn stamp(folder: &Path) -> Result<String, Error> {
        let Some(program) = Self::sweeper() else {
            return Ok(String::new());
        };
        for (_, target) in Self::roots(folder, &Real.builds_disk()) {
            Disk::fingerprints(&target)
                .iter()
                .for_each(|f| Disk::unread(f));
            Self::sweep(&program, "--stamp", &target, &target)?;
        }
        Ok(String::new())
    }

    pub fn used(tools: &Path, folder: &Path) -> Result<String, Error> {
        let Some(program) = Self::sweeper() else {
            return Ok(String::new());
        };
        let mut freed = 0;
        for (root, target) in Self::roots(folder, &Real.builds_disk()) {
            let stamp = target.join(STAMP);
            let Ok(at) = fs::metadata(&stamp).and_then(|m| m.modified()) else {
                continue;
            };
            if !Disk::fingerprints(&target)
                .iter()
                .any(|f| Disk::accessed(f).is_some_and(|read| read > at))
            {
                let _ = fs::remove_file(&stamp);
                continue;
            }
            let before = Disk::size(&target);
            let moved = root.join(STAMP);
            fs::rename(&stamp, &moved)
                .or_else(|_| fs::copy(&stamp, &moved).and_then(|_| fs::remove_file(&stamp)))
                .at(stamp.display().to_string())?;
            let swept = Self::sweep(&program, "--file", &root, &target);
            let _ = fs::remove_file(&moved);
            swept?;
            for dir in Disk::incremental(&target) {
                let _ = fs::remove_dir_all(dir);
            }
            freed += before.saturating_sub(Disk::size(&target));
        }
        if freed >= GB {
            say(
                tools,
                &format!(
                    "target-sweep: {} {} GB freed",
                    folder.display(),
                    Disk::gb(freed)
                ),
            );
        }
        Ok(String::new())
    }

    fn delete(tools: &Path, target: &Path, why: &str) -> Option<String> {
        let name = target.file_name()?.to_string_lossy();
        let gone = if name.ends_with(GONE) {
            target.to_path_buf()
        } else {
            target.with_file_name(format!("{name}{GONE}"))
        };
        if gone != target {
            let _ = fs::remove_dir_all(&gone);
            fs::rename(target, &gone).ok()?;
        }
        if !gone.exists() {
            return None;
        }
        let size = Disk::size(&gone);
        let line = match fs::remove_dir_all(&gone) {
            Ok(()) => format!(
                "target-sweep: deleted {}, {} GB freed ({why})",
                target.display(),
                Disk::gb(size)
            ),
            Err(e) => format!("target-sweep: could not delete {}: {e}", gone.display()),
        };
        say(tools, &line);
        Some(line)
    }

    pub fn drop_at(w: &dyn World, tools: &Path, folder: &Path) -> String {
        let targets = Self::targets(folder, &w.builds_disk());
        if targets.is_empty() || Busy::in_use(w, folder) {
            return String::new();
        }
        targets
            .iter()
            .filter_map(|t| Self::delete(tools, t, "job ended"))
            .collect::<Vec<_>>()
            .join("\n")
    }

    pub fn hook_tree(tools: &Path, json: &str) -> Option<PathBuf> {
        let hook: serde_json::Value = serde_json::from_str(json).ok()?;
        let id = hook["agent_id"].as_str().filter(|id| {
            !id.is_empty()
                && id
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        })?;
        Some(
            tools
                .parent()
                .unwrap_or(tools)
                .join(".claude/worktrees")
                .join(format!("agent-{id}")),
        )
    }

    fn drop_hook(tools: &Path) -> String {
        let mut text = String::new();
        let _ = std::io::stdin().read_to_string(&mut text);
        if let Some(tree) = Self::hook_tree(tools, &text) {
            Self::drop_at(&Real, tools, &tree);
        }
        String::new()
    }

    fn compact(w: &dyn World, tools: &Path, folders: &[PathBuf]) -> Option<String> {
        let free = || folders.first().map_or(100.0, |f| w.free_gb(f));
        let mark = DevHome::of(tools).join("state/builds-compact.at");
        let lately = fs::metadata(&mark)
            .and_then(|m| m.modified())
            .is_ok_and(|at| {
                w.now()
                    .duration_since(at)
                    .map_or(true, |d| d.as_secs() < HOUR)
            });
        if lately || !w.builds_mounted() || free() >= crate::diskfull::LOW_GB {
            return None;
        }
        let busy = Busy::of(w);
        let disk = w.builds_disk();
        if folders.iter().chain([&disk]).any(|f| busy.holds(f)) {
            return None;
        }
        let _ = fs::write(&mark, "");
        let line = match w.compact_builds() {
            Ok(()) => format!("builds disk: compacted, main disk {:.0} GB free", free()),
            Err(e) => format!("builds disk: not compacted: {e}"),
        };
        say(tools, &line);
        Some(line)
    }

    pub fn net_at(w: &dyn World, tools: &Path, places: &[PathBuf]) -> String {
        let now = w.now();
        let free = places.first().map_or(100.0, |p| w.free_gb(p));
        let mark = DevHome::of(tools).join("state/target-sweep.at");
        let fresh = fs::metadata(&mark)
            .and_then(|m| m.modified())
            .is_ok_and(|at| now.duration_since(at).map_or(true, |d| d.as_secs() < HOUR));
        if fresh && free >= LOW_GB {
            return String::new();
        }
        let _ = fs::write(&mark, "");
        let mut said = vec![];
        let mut seen: Option<Busy> = None;
        let disk = w.builds_disk();
        let folders: Vec<PathBuf> = places.iter().flat_map(|p| Disk::folders(p)).collect();
        let alone: Vec<PathBuf> = Disk::folders(&disk)
            .into_iter()
            .filter(|twin| !folders.iter().any(|f| f.file_name() == twin.file_name()))
            .collect();
        let with_twins = folders
            .iter()
            .map(|f| (f.clone(), Self::targets(f, &disk), free));
        let each = with_twins.chain(
            alone
                .into_iter()
                .map(|twin| (twin.clone(), Self::targets_in(&twin), LOW_GB)),
        );
        for (folder, targets, free) in each {
            if targets.is_empty() {
                continue;
            }
            if seen.get_or_insert_with(|| Busy::of(w)).holds(&folder) {
                continue;
            }
            for target in &targets {
                let why = if free < LOW_GB {
                    format!("free disk {free:.0} GB")
                } else {
                    let Some(idle) = Disk::newest(target)
                        .map(|n| now.duration_since(n).map_or(0, |d| d.as_secs()))
                        .filter(|i| *i >= IDLE)
                    else {
                        continue;
                    };
                    format!("idle {} h", idle / HOUR)
                };
                said.extend(Self::delete(tools, target, &why));
            }
        }
        said.extend(Self::compact(w, tools, &folders));
        said.join("\n")
    }
}
