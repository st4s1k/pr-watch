pub(crate) mod busy;
pub(crate) mod disk;
mod room;
mod worktrees;
mod world;

pub use worktrees::Worktrees;
pub use world::{Real, World};

use crate::cmds::devhome::DevHome;
use busy::Busy;
use disk::Disk;
use room::Room;

use crate::buildsdisk::{CompactReport, COMPACTED_MARK, WASTE_GB};
use crate::cmds::files::say;
use crate::error::IoAt;
use crate::loops::cmd::LoopCmd;
use crate::ship::cargo::Cargo;
use crate::warmseed::{RealSeed, WarmSeed};
use crate::Error;
use num_traits::ToPrimitive;
use std::fs;
use std::io::Read;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::SystemTime;

const ARGS: &str = "usage: prw-dev run target-sweep stamp <folder> | used <folder> | drop <folder> | drop --hook | net";
pub const NO_SWEEP: &str = "cargo-sweep is not installed: prw-dev run setup rust";
const STAMP: &str = "sweep.timestamp";
const HOUR: u64 = 3600;
pub(super) const IDLE: u64 = 24 * HOUR;
const LOW_GB: f64 = 30.0;
pub const BUILDS_LOW_GB: f64 = 10.0;
const GB: u64 = 1_000_000_000;
const GONE: &str = ".gone";
const SKIP_SAID: &str = "state/builds-skip-said.at";
pub const NET_FAILED: &str = "target-net.failed";
pub const COMPACT_FAILED: &str = "builds-compact.failed";
pub const COMPACT_STUCK: &str = "builds-compact.stuck";
const GAIN: f64 = 0.50;
const NEAR_USED_GB: f64 = 10.0;
const URGENT_FREE_GB: f64 = 25.0;
const URGENT_WASTE_GB: f64 = 10.0;
const URGENT_MARK: &str = "urgent";
const TARGETS: [&str; 4] = [
    "target",
    "dev/board-window/target",
    "rust/target",
    "dev/ticketboard/crates/ticketboard/target",
];
const CLONE_TARGETS: [&str; 5] = [
    "target",
    "dev/board-window/target/debug",
    "dev/board-window/target/tmp",
    "rust/target",
    "dev/ticketboard/crates/ticketboard/target",
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Clone,
    Folder,
    Waiting,
}

struct Candidate {
    newest: Option<SystemTime>,
    folder: PathBuf,
    target: PathBuf,
    why: String,
    low: bool,
    kind: Kind,
    on_builds: bool,
}

pub struct TargetSweep;

impl TargetSweep {
    pub fn run(tools: &Path, args: &[String]) -> Result<String, Error> {
        let words: Vec<&str> = args.iter().map(String::as_str).collect();
        match words.as_slice() {
            ["stamp", folder] => Self::stamp(
                &Cargo::home(),
                &Real::here().builds_disk(),
                tools,
                Path::new(folder),
            ),
            ["used", folder] => Self::used(
                tools,
                &Cargo::home(),
                &Real::here().builds_disk(),
                Path::new(folder),
            ),
            ["drop", "--hook"] => Ok(Self::drop_hook(tools)),
            ["drop", folder] => Ok(Self::drop_at(&Real::here(), tools, Path::new(folder))),
            ["net"] => Ok(Self::net_at(&Real::here(), tools, &Self::places(tools))),
            _ => Err(Error::Usage(ARGS.into())),
        }
    }

    pub fn places(tools: &Path) -> Vec<PathBuf> {
        let clone = tools.parent().unwrap_or(tools);
        vec![
            crate::reader::sessions::work_of(tools),
            clone.join(".claude/worktrees"),
        ]
    }

    fn twin(tools: &Path, folder: &Path, disk: &Path) -> Option<PathBuf> {
        let real = |path: &Path| fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        let parent = real(folder.parent()?);
        let ours = Self::places(tools)
            .iter()
            .any(|place| real(place) == parent);
        ours.then(|| disk.join(folder.file_name().unwrap_or_default()))
    }

    fn roots(tools: &Path, folder: &Path, disk: &Path) -> Vec<(PathBuf, PathBuf)> {
        let twin = Self::twin(tools, folder, disk);
        let mut found = vec![];
        for inside in ["", "dev/board-window"] {
            let root = folder.join(inside);
            let built = twin.as_ref().map(|twin| twin.join(inside).join("target"));
            if root.join("Cargo.toml").is_file() {
                found.extend(
                    std::iter::once(root.join("target"))
                        .chain(built)
                        .filter(|t| t.is_dir())
                        .map(|t| (root.clone(), t)),
                );
            }
        }
        found
    }

    fn targets_in_list(folder: &Path, list: &[&str]) -> Vec<PathBuf> {
        let all = list
            .iter()
            .flat_map(|t| [folder.join(t), folder.join(format!("{t}{GONE}"))]);
        all.filter(|t| fs::symlink_metadata(t).is_ok_and(|m| m.is_dir()))
            .collect()
    }

    fn targets_in(folder: &Path) -> Vec<PathBuf> {
        Self::targets_in_list(folder, &TARGETS)
    }

    fn clone_targets(clone: &Path) -> Vec<PathBuf> {
        Self::targets_in_list(clone, &CLONE_TARGETS)
    }

    fn targets(tools: &Path, folder: &Path, disk: &Path) -> Vec<PathBuf> {
        let mut all = Self::targets_in(folder);
        if let Some(twin) = Self::twin(tools, folder, disk) {
            all.extend(Self::targets_in(&twin));
        }
        all
    }

    fn sweeper(cargo: &Path) -> Option<PathBuf> {
        let program = cargo.join("bin/cargo-sweep");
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

    pub fn stamp(cargo: &Path, disk: &Path, tools: &Path, folder: &Path) -> Result<String, Error> {
        let Some(program) = Self::sweeper(cargo) else {
            return Ok(String::new());
        };
        Self::seed_before_stamp(tools, folder, disk);
        for (_, target) in Self::roots(tools, folder, disk) {
            for f in &Disk::fingerprints(&target) {
                Disk::unread(f);
            }
            if let Err(why) = Self::sweep(&program, "--stamp", &target, &target) {
                say(tools, &format!("target-sweep: {why}"));
            }
        }
        Ok(String::new())
    }

    fn seed_before_stamp(tools: &Path, folder: &Path, disk: &Path) {
        if !disk.is_dir() {
            return;
        }
        let Some(twin) = Self::twin(tools, folder, disk) else {
            return;
        };
        let Some(folder_name) = twin.file_name().and_then(|n| n.to_str()) else {
            return;
        };
        let work = folder.parent();
        let say_line = |line: &str| say(tools, line);
        let seed_world = RealSeed::with_say(&say_line);
        for inside in ["", "dev/board-window"] {
            if !folder.join(inside).join("Cargo.toml").is_file() {
                continue;
            }
            let rel = if inside.is_empty() {
                PathBuf::from("target")
            } else {
                Path::new(inside).join("target")
            };
            let target = twin.join(&rel);
            let candidates = WarmSeed::candidates_in(disk, &rel, folder_name, work);
            WarmSeed::seed(
                &seed_world,
                &target,
                &WarmSeed::label_of(folder_name, &rel),
                &candidates,
            );
        }
    }

    pub fn used(tools: &Path, cargo: &Path, disk: &Path, folder: &Path) -> Result<String, Error> {
        let Some(program) = Self::sweeper(cargo) else {
            return Ok(String::new());
        };
        let mut freed = 0;
        for (root, target) in Self::roots(tools, folder, disk) {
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

    fn free_of(w: &dyn World, target: &Path, on_builds: bool) -> Option<f64> {
        if on_builds {
            w.builds_free_gb()
        } else {
            Some(w.free_gb(target.parent().unwrap_or(target)))
        }
    }

    fn freed_gb(
        w: &dyn World,
        target: &Path,
        on_builds: bool,
        size: u64,
        before: Option<f64>,
    ) -> String {
        let size_gb = size.to_f64().unwrap_or_default() / 1e9;
        let after = Self::free_of(w, target, on_builds);
        let gb = match (before, after) {
            (Some(b), Some(a)) => (a - b).max(0.0).min(size_gb),
            _ => size_gb,
        };
        format!("{gb:.1}")
    }

    fn delete(
        w: &dyn World,
        tools: &Path,
        target: &Path,
        on_builds: bool,
        why: &str,
    ) -> Option<String> {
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
        let before = Self::free_of(w, target, on_builds);
        let line = match fs::remove_dir_all(&gone) {
            Ok(()) => format!(
                "target-sweep: deleted {}, {} GB freed ({why})",
                target.display(),
                Self::freed_gb(w, target, on_builds, size, before)
            ),
            Err(e) => format!("target-sweep: could not delete {}: {e}", gone.display()),
        };
        say(tools, &line);
        Some(line)
    }

    fn delete_but_release(
        w: &dyn World,
        tools: &Path,
        target: &Path,
        on_builds: bool,
        why: &str,
    ) -> Option<String> {
        if !target.ends_with("dev/board-window/target") {
            return Self::delete(w, tools, target, on_builds, why);
        }
        let before = Self::free_of(w, target, on_builds);
        let mut size = 0;
        for entry in fs::read_dir(target).ok()?.flatten() {
            if entry.file_name() == "release" {
                continue;
            }
            let path = entry.path();
            size += Disk::size(&path);
            let _ = if path.is_dir() {
                fs::remove_dir_all(&path)
            } else {
                fs::remove_file(&path)
            };
        }
        let line = format!(
            "target-sweep: deleted {} but release, {} GB freed ({why})",
            target.display(),
            Self::freed_gb(w, target, on_builds, size, before)
        );
        (size > 0).then(|| {
            say(tools, &line);
            line
        })
    }

    pub fn drop_at(w: &dyn World, tools: &Path, folder: &Path) -> String {
        let disk = w.builds_disk();
        let targets = Self::targets(tools, folder, &disk);
        if targets.is_empty() || Busy::in_use(w, folder) {
            return String::new();
        }
        targets
            .iter()
            .filter_map(|t| Self::delete(w, tools, t, Room::on_builds(t, &disk), "job ended"))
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
            Self::drop_at(&Real::here(), tools, &tree);
        }
        String::new()
    }

    fn compact(w: &dyn World, tools: &Path, free: f64) -> Option<String> {
        let want = w.builds_want();
        let wanted = want.exists();
        if !w.builds_mounted() {
            let _ = fs::remove_file(&want);
            let line = if w.builds_image_exists() {
                match w.attach_builds() {
                    Ok(_) => format!(
                        "builds disk: attached again, it was detached (image {:.0} GB)",
                        w.builds_image_gb()
                    ),
                    Err(e) => format!("builds disk: not attached: {e}"),
                }
            } else {
                format!(
                    "builds disk: not attached: no image at {}",
                    w.builds_image().display()
                )
            };
            return Self::skipped(w, tools, line);
        }
        let state = DevHome::of(tools).join("state");
        let mark = state.join("builds-compact.at");
        let waste = w.builds_waste_gb();
        let stuck = state.join(COMPACT_STUCK).is_file();
        let urgent = free < URGENT_FREE_GB && waste >= URGENT_WASTE_GB;
        let over = waste >= WASTE_GB || urgent || (stuck && waste > NEAR_USED_GB);
        let urgent_mark = fs::read_to_string(&mark).is_ok_and(|t| t.trim() == URGENT_MARK);
        let tried = Self::within_the_hour(&mark, w.now()) && (!urgent || urgent_mark);
        if !wanted && (tried || !over) {
            let line =
                format!("builds disk: not compacted: tried under an hour ago, {waste:.0} GB waste");
            return over.then(|| Self::skipped(w, tools, line)).flatten();
        }
        if !wanted {
            let _ = fs::write(&want, "");
        }
        let mark_body = if urgent { URGENT_MARK } else { "" };
        let sessions = DevHome::of(tools).join("sessions");
        let busy = Busy::of(w);
        if busy.holds(&w.builds_disk()) || busy.builds() || busy.builds_sessions(&sessions) {
            let line = if !wanted {
                "builds disk: compact wanted, new builds wait up to an hour"
            } else if Self::within_the_hour(&want, w.now()) {
                return None;
            } else {
                let _ = fs::remove_file(&want);
                let _ = fs::write(&mark, mark_body);
                "builds disk: not compacted: held for an hour, builds go on"
            };
            say(tools, line);
            return Some(line.into());
        }
        let _ = fs::write(&mark, mark_body);
        let compacted = w.compact_builds();
        let result = match compacted {
            Ok(report) => {
                let after = w.builds_image_gb();
                let leftover = (after - w.builds_used_gb()).max(0.0);
                let gave = report.given_back_gb();
                let force = Self::forced(&report);
                if leftover <= NEAR_USED_GB || (leftover < WASTE_GB && gave >= waste * GAIN) {
                    Self::compacted_ok(&state);
                    let line = format!(
                        "builds disk: compacted, main disk {:.0} GB free, {gave:.0} of {waste:.0} GB waste given back{force}",
                        w.free_gb(tools)
                    );
                    say(tools, &line);
                    Some(line)
                } else {
                    let line = format!(
                        "builds disk: compact gave back {gave:.0} of {waste:.0} GB waste, image still {after:.0} GB{force}"
                    );
                    Some(Self::no_gain(w, tools, &state, line))
                }
            }
            Err(e) => {
                let _ = fs::write(state.join(COMPACT_FAILED), e.to_string());
                let line = format!("builds disk: not compacted: {e}");
                say(tools, &line);
                Some(line)
            }
        };
        let _ = fs::remove_file(&want);
        result
    }

    fn forced(report: &CompactReport) -> &'static str {
        if report.forced_detach {
            ", forced detach"
        } else {
            ""
        }
    }

    pub fn note_attach(tools: &Path, report: &CompactReport) {
        let Some(err) = &report.compact_err else {
            return;
        };
        let state = DevHome::of(tools).join("state");
        let _ = fs::create_dir_all(&state);
        let _ = fs::write(state.join(COMPACT_FAILED), err);
        say(tools, &format!("builds disk: not compacted: {err}"));
    }

    fn compacted_ok(state: &Path) {
        let _ = fs::write(state.join(COMPACTED_MARK), "");
        let _ = fs::remove_file(state.join(COMPACT_FAILED));
        let _ = fs::remove_file(state.join(COMPACT_STUCK));
    }

    fn no_gain(w: &dyn World, tools: &Path, state: &Path, line: String) -> String {
        let stuck = state.join(COMPACT_STUCK);
        let runs = fs::read_to_string(&stuck)
            .ok()
            .and_then(|t| t.trim().parse::<u32>().ok())
            .unwrap_or(0)
            + 1;
        if runs < 2 {
            let _ = fs::write(&stuck, runs.to_string());
            say(tools, &line);
            return line;
        }
        match w.recreate_builds() {
            Ok(report) => {
                Self::compacted_ok(state);
                let line = format!(
                    "builds disk: compacted by a fresh image, {:.0} GB given back{}",
                    report.given_back_gb(),
                    Self::forced(&report)
                );
                say(tools, &line);
                line
            }
            Err(e) => {
                let _ = fs::write(state.join(COMPACT_FAILED), e.to_string());
                let line = format!("builds disk: not compacted: fresh image failed: {e}");
                say(tools, &line);
                line
            }
        }
    }

    fn skipped(w: &dyn World, tools: &Path, line: String) -> Option<String> {
        let mark = DevHome::of(tools).join(SKIP_SAID);
        if Self::within_the_hour(&mark, w.now()) {
            return None;
        }
        let _ = fs::write(&mark, "");
        say(tools, &line);
        Some(line)
    }

    pub fn net_kept(tools: &Path, net: impl FnOnce() -> Result<String, Error>) {
        let failed = DevHome::of(tools).join("state").join(NET_FAILED);
        let said = match catch_unwind(AssertUnwindSafe(net)) {
            Ok(Ok(_)) => {
                let _ = fs::remove_file(&failed);
                return;
            }
            Ok(Err(why)) => why.to_string(),
            Err(panic) => LoopCmd::panic_line(panic.as_ref()),
        };
        let _ = fs::write(&failed, said);
    }

    fn within_the_hour(mark: &Path, now: SystemTime) -> bool {
        fs::metadata(mark)
            .and_then(|m| m.modified())
            .is_ok_and(|at| now.duration_since(at).map_or(true, |d| d.as_secs() < HOUR))
    }

    fn clone_candidates(w: &dyn World, tools: &Path, seen: &mut Option<Busy>) -> Vec<Candidate> {
        let Some(clone) = tools.parent() else {
            return vec![];
        };
        Self::clone_targets(clone)
            .into_iter()
            .filter(|target| !seen.get_or_insert_with(|| Busy::of(w)).holds(target))
            .map(|target| Candidate {
                newest: Disk::newest(&target),
                folder: clone.to_path_buf(),
                target,
                why: String::new(),
                low: false,
                kind: Kind::Clone,
                on_builds: false,
            })
            .collect()
    }

    fn folder_candidates(
        w: &dyn World,
        tools: &Path,
        places: &[PathBuf],
        low_main: bool,
        seen: &mut Option<Busy>,
    ) -> Vec<Candidate> {
        let state = DevHome::of(tools).join("state");
        let disk = w.builds_disk();
        let folders: Vec<PathBuf> = places.iter().flat_map(|p| Disk::folders(p)).collect();
        let alone: Vec<PathBuf> = Disk::folders(&disk)
            .into_iter()
            .filter(|twin| !folders.iter().any(|f| f.file_name() == twin.file_name()))
            .collect();
        let with_twins = folders
            .iter()
            .map(|f| (f.clone(), Self::targets(tools, f, &disk)));
        let each = with_twins.chain(alone.into_iter().map(|twin| {
            let targets = Self::targets_in(&twin);
            (twin, targets)
        }));
        let mut found = vec![];
        for (folder, targets) in each {
            if targets.is_empty() {
                continue;
            }
            let busy = seen.get_or_insert_with(|| Busy::of(w));
            let ships = low_main && {
                let commits = busy.ship_commits_in(&folder);
                !commits.is_empty() && worktrees::Worktrees::waits_clean(&folder, &commits)
            };
            let held = if ships {
                Busy::lane_holds(&state, &folder)
            } else {
                Busy::state_holds(&state, &folder)
            };
            if held || busy.holds_work(&folder) {
                continue;
            }
            found.extend(targets.into_iter().map(|target| Candidate {
                newest: Disk::newest(&target),
                folder: folder.clone(),
                on_builds: Room::on_builds(&target, &disk),
                target,
                why: String::new(),
                low: false,
                kind: if ships { Kind::Waiting } else { Kind::Folder },
            }));
        }
        found
    }

    fn seeds(entries: &mut [Candidate]) -> Vec<usize> {
        entries.sort_by_key(|c| std::cmp::Reverse(c.newest));
        let mut seeds = vec![];
        for on_builds in [false, true] {
            let newest = entries
                .iter()
                .position(|c| c.on_builds == on_builds && Disk::has_fingerprints(&c.target));
            seeds.extend(newest);
        }
        seeds
    }

    fn picked(entries: Vec<Candidate>, room: &Room, now: SystemTime) -> Vec<Candidate> {
        let mut entries = entries;
        let seeds = Self::seeds(&mut entries);
        let mut picked: Vec<Candidate> = entries
            .into_iter()
            .enumerate()
            .filter(|(at, _)| !seeds.contains(at))
            .filter_map(|(_, mut c)| {
                let (why, low) = room.why(c.on_builds, c.newest, now)?;
                c.why = why;
                c.low = low;
                Some(c)
            })
            .collect();
        picked.sort_by_key(|c| c.newest);
        picked
    }

    fn delete_oldest(
        w: &dyn World,
        tools: &Path,
        places: &[PathBuf],
        picked: Vec<Candidate>,
    ) -> Vec<String> {
        let state = DevHome::of(tools).join("state");
        let mut said = vec![];
        for c in picked {
            if c.low && Room::read(w, places).reached(c.on_builds) {
                continue;
            }
            let ok = if c.kind == Kind::Clone {
                !Busy::in_use(w, &c.target)
            } else if c.kind == Kind::Waiting {
                !Busy::lane_holds(&state, &c.folder) && !Busy::of(w).holds_work(&c.folder)
            } else {
                !Busy::state_holds(&state, &c.folder) && !Busy::in_use(w, &c.folder)
            };
            if ok {
                said.extend(if c.kind == Kind::Waiting {
                    Self::delete_but_release(w, tools, &c.target, c.on_builds, &c.why)
                } else {
                    Self::delete(w, tools, &c.target, c.on_builds, &c.why)
                });
            }
        }
        said
    }

    pub fn net_at(w: &dyn World, tools: &Path, places: &[PathBuf]) -> String {
        let now = w.now();
        let room = Room::read(w, places);
        let state = DevHome::of(tools).join("state");
        let mark = state.join("target-sweep.at");
        let mut said: Vec<String> = Self::compact(w, tools, room.main).into_iter().collect();
        if Self::within_the_hour(&mark, now) && room.main >= LOW_GB && !room.builds_low() {
            return said.join("\n");
        }
        if let Err(why) = fs::write(&mark, "") {
            say(tools, &format!("target-sweep: {}: {why}", mark.display()));
        }
        let mut seen: Option<Busy> = None;
        let mut entries = Self::folder_candidates(w, tools, places, room.main < LOW_GB, &mut seen);
        entries.extend(Self::clone_candidates(w, tools, &mut seen));
        let picked = Self::picked(entries, &room, now);
        said.extend(Self::delete_oldest(w, tools, places, picked));
        said.extend(worktrees::Worktrees::prune_at(
            w, tools, places, now, &mut seen,
        ));
        if let Some(why) = crate::cmds::linuxtest::should_remove_target_volume(
            w.linux_target_gb(),
            Some(room.main),
            LOW_GB,
            w.linux_test_running(),
        ) {
            let line = match w.remove_linux_target() {
                Ok(()) => format!(
                    "target-sweep: removed {} ({why})",
                    crate::cmds::linuxtest::TARGET_VOLUME
                ),
                Err(e) => format!(
                    "target-sweep: could not remove {}: {e}",
                    crate::cmds::linuxtest::TARGET_VOLUME
                ),
            };
            say(tools, &line);
            said.push(line);
        }
        said.join("\n")
    }
}
