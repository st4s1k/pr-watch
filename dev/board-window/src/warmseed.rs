use crate::cmds::targetsweep::busy::Busy;
use crate::cmds::targetsweep::disk::Disk;
use crate::cmds::targetsweep::Real as SweepWorld;
use crate::ship::cargo::Cargo;
use std::cell::OnceCell;
use std::ffi::OsStr;
use std::fs::{self, File};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::{Instant, SystemTime};

const RUSTC_INFO: &str = ".rustc_info.json";
const STAMP: &str = "sweep.timestamp";
const CARGO_LOCK: &str = ".cargo-lock";
const GONE: &str = ".gone";
const SEEDING: &str = ".seeding";

type Say = Box<dyn Fn(&str) + Send + Sync>;

static RUSTC: OnceLock<Option<String>> = OnceLock::new();
static SAY: OnceLock<Say> = OnceLock::new();

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SeedCandidate {
    pub target: PathBuf,
    pub label: String,
    pub check_busy: Vec<PathBuf>,
}

pub trait SeedWorld {
    fn busy(&self, path: &Path) -> bool;
    fn rustc(&self) -> Option<String>;
    fn clone_dir(&self, from: &Path, to: &Path) -> bool;
    fn say(&self, line: &str);
    fn same_volume(&self, a: &Path, b: &Path) -> bool {
        WarmSeed::same_volume(a, b)
    }
}

pub struct RealSeed<'a> {
    busy: OnceCell<Busy>,
    say: &'a dyn Fn(&str),
}

impl<'a> RealSeed<'a> {
    pub fn with_say(say: &'a dyn Fn(&str)) -> RealSeed<'a> {
        RealSeed {
            busy: OnceCell::new(),
            say,
        }
    }

    fn read_rustc() -> Option<String> {
        let cargo_rustc = Cargo::home().join("bin/rustc");
        let bin = if cargo_rustc.is_file() {
            cargo_rustc
        } else {
            PathBuf::from("rustc")
        };
        let out = Command::new(bin)
            .arg("-vV")
            .stdin(Stdio::null())
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
        text.starts_with("rustc ").then_some(text)
    }

    pub fn clone_apfs(from: &Path, to: &Path) -> bool {
        #[cfg(target_os = "macos")]
        {
            Command::new("/bin/cp")
                .args(["-c", "-R", "-p"])
                .arg(from)
                .arg(to)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .is_ok_and(|s| s.success())
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = (from, to);
            false
        }
    }
}

impl SeedWorld for RealSeed<'_> {
    fn busy(&self, path: &Path) -> bool {
        let busy = self.busy.get_or_init(|| Busy::of(&SweepWorld::here()));
        busy.holds(path)
    }

    fn rustc(&self) -> Option<String> {
        RUSTC.get_or_init(Self::read_rustc).clone()
    }

    fn clone_dir(&self, from: &Path, to: &Path) -> bool {
        Self::clone_apfs(from, to)
    }

    fn say(&self, line: &str) {
        (self.say)(line);
    }
}

struct Ranked<'a> {
    newest: Option<SystemTime>,
    candidate: &'a SeedCandidate,
}

pub struct WarmSeed;

impl WarmSeed {
    pub fn say_through(say: impl Fn(&str) + Send + Sync + 'static) {
        let _ = SAY.set(Box::new(say));
    }

    pub fn seed_cmd(cmd: &Command) {
        let say = |line: &str| {
            if let Some(say) = SAY.get() {
                say(line);
            }
        };
        if let Some(target) = Self::root_of(cmd).and_then(|root| Self::target_for(&root)) {
            Self::seed_target(&target, &say);
        }
    }

    fn uses_session_target(label: &str) -> bool {
        matches!(label, "build" | "fix" | "check" | "plan" | "review")
    }

    pub fn session_target(
        label: &str,
        dir: &Path,
        work: &Path,
        dev: &str,
        fix: &str,
        lane_runner: bool,
    ) -> Option<PathBuf> {
        if !Self::uses_session_target(label) {
            return None;
        }
        let real = |p: &Path| fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
        let dir = real(dir);
        let work = real(work);
        if let Some(tree) = dir
            .ancestors()
            .find(|a| a.parent().is_some_and(|p| p == work))
        {
            return Some(tree.join("target"));
        }
        if lane_runner {
            let name = if label == "fix" { fix } else { dev };
            if !name.is_empty() {
                return Some(work.join(name).join("target"));
            }
        }
        None
    }

    pub fn root_of(cmd: &Command) -> Option<PathBuf> {
        let here = cmd
            .get_current_dir()
            .map(Path::to_path_buf)
            .or_else(|| std::env::current_dir().ok())?;
        let args: Vec<&OsStr> = cmd.get_args().collect();
        let named = args
            .iter()
            .enumerate()
            .find_map(|(i, arg)| match arg.to_str()? {
                "--manifest-path" => args.get(i + 1).map(PathBuf::from),
                other => other.strip_prefix("--manifest-path=").map(PathBuf::from),
            });
        match named {
            Some(manifest) => here.join(manifest).parent().map(Path::to_path_buf),
            None => Some(here),
        }
    }

    pub fn target_for(root: &Path) -> Option<PathBuf> {
        let root = fs::canonicalize(root).ok()?;
        root.ancestors()
            .any(|folder| folder.join(".git").exists())
            .then(|| root.join("target"))
    }

    pub fn seed_target(target: &Path, say: &dyn Fn(&str)) -> bool {
        let Some(top) = target
            .ancestors()
            .skip(1)
            .find(|folder| folder.join(".git").exists())
        else {
            return false;
        };
        let (Some(work), Some(folder), Ok(rel)) = (
            top.parent(),
            top.file_name().and_then(|n| n.to_str()),
            target.strip_prefix(top),
        ) else {
            return false;
        };
        let candidates = Self::candidates_in(work, rel, folder, None);
        Self::seed(
            &RealSeed::with_say(say),
            target,
            &Self::label_of(folder, rel),
            &candidates,
        )
    }

    pub fn rustc_of(target: &Path) -> Option<String> {
        let text = fs::read_to_string(target.join(RUSTC_INFO)).ok()?;
        let value: serde_json::Value = serde_json::from_str(&text).ok()?;
        let outputs = value.get("outputs")?.as_object()?;
        outputs.values().find_map(|entry| {
            let out = entry.get("stdout")?.as_str()?.trim();
            out.starts_with("rustc ").then(|| out.to_string())
        })
    }

    pub fn label_of(folder: &str, rel: &Path) -> String {
        if rel == Path::new("target") {
            folder.to_string()
        } else {
            let crate_rel = rel.parent().unwrap_or(rel);
            format!("{folder}/{}", crate_rel.display())
        }
    }

    pub fn candidates_in(
        root: &Path,
        rel: &Path,
        exclude: &str,
        work: Option<&Path>,
    ) -> Vec<SeedCandidate> {
        Disk::folders(root)
            .into_iter()
            .filter_map(|dir| {
                let name = dir.file_name()?.to_str()?;
                if name == exclude
                    || name.starts_with('.')
                    || name.ends_with(GONE)
                    || name.contains(SEEDING)
                {
                    return None;
                }
                let target = dir.join(rel);
                let mut check_busy = vec![dir.clone()];
                if let Some(work_dir) = work {
                    if work_dir != root {
                        check_busy.push(work_dir.join(name));
                    }
                }
                Some(SeedCandidate {
                    target,
                    label: Self::label_of(name, rel),
                    check_busy,
                })
            })
            .collect()
    }

    pub fn hand_candidates(folder: &Path, tools: &Path, rel: &Path) -> Vec<SeedCandidate> {
        let exclude = folder
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        let mut all = folder
            .parent()
            .map(|work| Self::candidates_in(work, rel, exclude, None))
            .unwrap_or_default();
        if let Some(clone) = tools.parent() {
            let same = fs::canonicalize(clone).ok() == fs::canonicalize(folder).ok();
            if !same {
                let target = clone.join(rel);
                let name = clone.file_name().and_then(|n| n.to_str()).unwrap_or("main");
                all.push(SeedCandidate {
                    label: Self::label_of(name, rel),
                    check_busy: vec![target.clone()],
                    target,
                });
            }
        }
        all
    }

    fn is_temp_or_gone(path: &Path) -> bool {
        path.components().any(|c| {
            c.as_os_str()
                .to_str()
                .is_some_and(|s| s.ends_with(GONE) || s.contains(SEEDING))
        })
    }

    pub fn same_volume(a: &Path, b: &Path) -> bool {
        fs::metadata(a)
            .ok()
            .zip(fs::metadata(b).ok())
            .is_some_and(|(ma, mb)| ma.dev() == mb.dev())
    }

    fn clean_leftovers(parent: &Path, name: &str) {
        let prefix = format!("{name}{SEEDING}-");
        for entry in fs::read_dir(parent).into_iter().flatten().flatten() {
            if entry
                .file_name()
                .to_str()
                .is_some_and(|n| n.starts_with(&prefix))
            {
                let path = entry.path();
                let _ = if path.is_dir() {
                    fs::remove_dir_all(&path)
                } else {
                    fs::remove_file(&path)
                };
            }
        }
    }

    pub fn seed(
        w: &dyn SeedWorld,
        target: &Path,
        target_label: &str,
        candidates: &[SeedCandidate],
    ) -> bool {
        if Disk::has_fingerprints(target) || !candidates.iter().any(|c| c.target.is_dir()) {
            return false;
        }
        let Some(parent) = target.parent() else {
            return false;
        };
        let Some(name) = target.file_name().and_then(|n| n.to_str()) else {
            return false;
        };
        if fs::create_dir_all(parent).is_err() {
            return false;
        }
        let lock_path = parent.join(format!("{name}{SEEDING}.lock"));
        let Ok(lock) = File::options()
            .create(true)
            .write(true)
            .truncate(false)
            .open(&lock_path)
        else {
            return false;
        };
        if lock.lock().is_err() {
            return false;
        }
        if Disk::has_fingerprints(target) {
            return false;
        }
        Self::clean_leftovers(parent, name);
        let Some(rustc) = w.rustc() else {
            return false;
        };
        let target_canon = fs::canonicalize(target).unwrap_or_else(|_| target.to_path_buf());
        let mut ranked: Vec<Ranked<'_>> = candidates
            .iter()
            .filter(|c| !Self::is_temp_or_gone(&c.target) && c.target.is_dir())
            .filter(|c| {
                fs::canonicalize(&c.target).unwrap_or_else(|_| c.target.clone()) != target_canon
            })
            .filter(|c| w.same_volume(parent, &c.target))
            .filter(|c| Disk::has_fingerprints(&c.target))
            .filter(|c| Self::rustc_of(&c.target).as_deref() == Some(rustc.as_str()))
            .map(|candidate| Ranked {
                newest: Disk::newest(&candidate.target),
                candidate,
            })
            .collect();
        ranked.sort_by_key(|r| std::cmp::Reverse(r.newest));
        let Some(picked) = ranked.into_iter().find(|r| {
            !w.busy(&r.candidate.target) && !r.candidate.check_busy.iter().any(|p| w.busy(p))
        }) else {
            return false;
        };
        let temp = parent.join(format!("{name}{SEEDING}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&temp);
        let started = Instant::now();
        if !w.clone_dir(&picked.candidate.target, &temp) {
            let _ = fs::remove_dir_all(&temp);
            return false;
        }
        let _ = fs::remove_file(temp.join(STAMP));
        let _ = fs::remove_file(temp.join(CARGO_LOCK));
        if target.exists() {
            let _ = fs::remove_dir_all(target);
        }
        if fs::rename(&temp, target).is_err() {
            let _ = fs::remove_dir_all(&temp);
            return false;
        }
        let secs = started.elapsed().as_secs();
        w.say(&format!(
            "{target_label} starts warm from {}, {secs} s",
            picked.candidate.label
        ));
        true
    }
}
