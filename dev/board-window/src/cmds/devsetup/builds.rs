use super::compilers::CompilerLimit;
use super::folders::FOLDERS;
use super::Setup;
use crate::buildsdisk::{BuildsDisk, NO_INDEX, NO_LOG, WORK_ROOT};
use crate::cmds::devhome::DevHome;
use crate::cmds::targetsweep::busy::Busy;
use crate::cmds::targetsweep::{Real as SweepWorld, Worktrees};
use crate::Error;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::Command;

pub trait BuildsWorld {
    fn volume(&self) -> PathBuf;
    fn mounted(&self) -> bool;
    fn volume_in_use(&self) -> bool;
    fn held(&self, folder: &Path) -> bool;
    fn runner_in_flight(&self) -> bool;
    fn remount(&self) -> Result<(), Error>;
    fn detach_image(&self) -> Result<bool, Error>;
    fn add_worktree(&self, at: &Path) -> bool;
    fn remove_worktree(&self, at: &Path) -> Result<(), Error>;
    fn worktrees(&self) -> Vec<PathBuf>;
    fn move_into(&self, from: &Path, to: &Path) -> bool;
    fn compiler(&self) -> Option<PathBuf>;
}

#[derive(Debug, Default, PartialEq)]
pub struct Moved {
    pub did: Vec<String>,
    pub waits: Vec<String>,
}

pub struct BuildsPart<'a> {
    pub w: &'a dyn BuildsWorld,
    pub work: &'a Path,
}

impl BuildsPart<'_> {
    pub fn ensure(s: &mut Setup) {
        println!("Builds volume");
        let disk = BuildsDisk::here();
        let w = RealBuilds::of(&s.t, &s.repo, &disk);
        let moved = BuildsPart {
            w: &w,
            work: &s.work,
        }
        .setup();
        for line in moved.did.iter().chain(&moved.waits) {
            s.say(format!("builds: {line}"));
        }
    }

    pub fn setup(&self) -> Moved {
        let volume = self.w.volume();
        if !self.w.mounted() {
            return Moved {
                did: vec![],
                waits: vec![format!(
                    "{} not mounted: builds stay where they are",
                    volume.display()
                )],
            };
        }
        let mut m = Moved::default();
        self.marks(&volume, &mut m);
        let moved = self.moves();
        m.did.extend(moved.did);
        m.waits.extend(moved.waits);
        if m.did.is_empty() && m.waits.is_empty() {
            m.did.push(format!("there at {}", self.root().display()));
        }
        m
    }

    pub fn moves(&self) -> Moved {
        let mut m = Moved::default();
        if self.w.mounted() && self.root_ready(&mut m) {
            self.folders(&mut m);
            if self.link(&mut m) {
                self.drain(&mut m);
            }
        }
        match self.w.detach_image() {
            Ok(true) => m
                .did
                .push("the image is detached, its file stays".to_string()),
            Ok(false) => {}
            Err(why) => m.waits.push(format!("the image: {why}")),
        }
        m
    }

    fn root(&self) -> PathBuf {
        self.w.volume().join(WORK_ROOT)
    }

    fn old(&self) -> Option<PathBuf> {
        let old = PathBuf::from(format!("{}.noindex", self.work.display()));
        let real = fs::symlink_metadata(&old).is_ok_and(|m| m.is_dir());
        (real && fs::canonicalize(&old).ok() != fs::canonicalize(self.root()).ok()).then_some(old)
    }

    fn marks(&self, volume: &Path, m: &mut Moved) {
        if !volume.join(NO_INDEX).exists() {
            match fs::write(volume.join(NO_INDEX), "") {
                Ok(()) => m.did.push("Spotlight off".to_string()),
                Err(why) => m.waits.push(format!("Spotlight not off: {why}")),
            }
        }
        if volume.join(NO_LOG).is_file() {
            return;
        }
        if let Err(why) = Self::put_no_log(volume) {
            m.waits.push(format!("fsevents log not off: {why}"));
            return;
        }
        if self.w.volume_in_use() {
            m.did
                .push("fsevents log off from its next mount (in use now)".to_string());
            return;
        }
        match self.w.remount() {
            Ok(()) => m
                .did
                .push("fsevents log off, the volume mounted again".to_string()),
            Err(why) => m
                .waits
                .push(format!("fsevents log off from its next mount: {why}")),
        }
    }

    fn put_no_log(volume: &Path) -> std::io::Result<()> {
        let no_log = volume.join(NO_LOG);
        let events = no_log.parent().unwrap_or(volume);
        let put = || fs::create_dir_all(events).and_then(|()| fs::write(&no_log, ""));
        if put().is_ok() {
            return Ok(());
        }
        let aside = (1..100)
            .map(|n| match n {
                1 => volume.join(".fseventsd-was"),
                _ => volume.join(format!(".fseventsd-was-{n}")),
            })
            .find(|p| fs::symlink_metadata(p).is_err())
            .ok_or_else(|| std::io::Error::other("no free name beside .fseventsd"))?;
        fs::rename(events, aside)?;
        put()
    }

    fn root_ready(&self, m: &mut Moved) -> bool {
        let root = self.root();
        if !root.is_dir() {
            if let Err(why) = fs::create_dir_all(&root) {
                m.waits.push(format!("{} not made: {why}", root.display()));
                return false;
            }
            m.did.push(format!("work root made: {}", root.display()));
        }
        if let Some(program) = self.w.compiler() {
            match CompilerLimit::switch_on(&root, &program) {
                Ok(true) => m.did.push(format!(
                    "compiler limit: {}",
                    CompilerLimit::config_in(&root).display()
                )),
                Ok(false) => {}
                Err(why) => m.waits.push(format!("compiler limit not written: {why}")),
            }
        }
        true
    }

    fn folders(&self, m: &mut Moved) {
        let root = self.root();
        for name in FOLDERS {
            let at = root.join(name);
            if at.join(".git").exists() {
                continue;
            }
            if self.w.add_worktree(&at) {
                m.did.push(format!("{name}: made on the volume"));
            } else {
                m.waits
                    .push(format!("{name}: not made (git worktree add failed)"));
            }
        }
    }

    fn lane_trees(&self, old: &Path) -> Vec<PathBuf> {
        self.w
            .worktrees()
            .into_iter()
            .filter(|tree| tree.parent() == Some(old))
            .filter(|tree| {
                tree.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(Worktrees::is_runner)
            })
            .collect()
    }

    fn link(&self, m: &mut Moved) -> bool {
        let root = self.root();
        let now = fs::read_link(self.work).ok();
        if now.as_deref() == Some(root.as_path()) {
            return true;
        }
        if now.is_none() && fs::symlink_metadata(self.work).is_ok() {
            m.waits.push(format!(
                "{} is a folder, not a link: left as it is",
                self.work.display()
            ));
            return false;
        }
        let in_use: Vec<String> = self
            .old()
            .map(|old| self.lane_trees(&old))
            .unwrap_or_default()
            .iter()
            .filter(|tree| self.w.held(tree))
            .filter_map(|tree| tree.file_name()?.to_str().map(String::from))
            .collect();
        if self.w.runner_in_flight() || !in_use.is_empty() {
            let who = if in_use.is_empty() {
                "a runner has an item in flight".to_string()
            } else {
                format!("{} in use", in_use.join(", "))
            };
            m.waits.push(format!(
                "{}: stays on the main disk for now, {who}",
                self.work.display()
            ));
            return false;
        }
        let next = self.work.with_extension("next");
        let _ = fs::remove_file(&next);
        match symlink(&root, &next).and_then(|()| fs::rename(&next, self.work)) {
            Ok(()) => {
                m.did.push(format!(
                    "{}: a link to {}",
                    self.work.display(),
                    root.display()
                ));
                true
            }
            Err(why) => {
                let _ = fs::remove_file(&next);
                m.waits
                    .push(format!("{}: not linked: {why}", self.work.display()));
                false
            }
        }
    }

    fn drain(&self, m: &mut Moved) {
        let Some(old) = self.old() else {
            return;
        };
        let root = self.root();
        for tree in self.lane_trees(&old) {
            let name = tree.file_name().unwrap_or_default().to_string_lossy();
            if self.w.runner_in_flight() || self.w.held(&tree) {
                m.waits.push(format!("old {name}: in use, goes later"));
                continue;
            }
            let new = root.join(&*name);
            if !new.join(".git").exists() && !self.w.add_worktree(&new) {
                m.waits
                    .push(format!("{name}: not made on the volume, old one kept"));
                continue;
            }
            match self
                .w
                .remove_worktree(&tree)
                .and_then(|()| symlink(&new, &tree).map_err(Error::from))
            {
                Ok(()) => m.did.push(format!(
                    "old {name}: removed from the main disk, a link to the new one"
                )),
                Err(why) => m.waits.push(format!("old {name}: left: {why}")),
            }
        }
        let left = self
            .w
            .worktrees()
            .iter()
            .filter(|tree| tree.starts_with(&old))
            .count();
        if left > 0 {
            m.waits.push(format!(
                "{}: {left} worktrees left, it becomes a link when they end",
                old.display()
            ));
            return;
        }
        if self.w.held(&old) {
            m.waits
                .push(format!("{}: in use, becomes a link later", old.display()));
            return;
        }
        self.empty_into_root(&old, m);
    }

    fn empty_into_root(&self, old: &Path, m: &mut Moved) {
        let root = self.root();
        let loose: Vec<PathBuf> = fs::read_dir(old)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.file_name().is_some_and(|n| n != ".cargo"))
            .collect();
        for path in &loose {
            let name = path.file_name().unwrap_or_default();
            if fs::read_link(path).is_ok_and(|to| to.starts_with(&root)) {
                continue;
            }
            if fs::symlink_metadata(root.join(name)).is_ok() || !self.w.move_into(path, &root) {
                m.waits.push(format!(
                    "{}: not moved, {} is left a folder",
                    path.display(),
                    old.display()
                ));
                return;
            }
        }
        let linked = fs::remove_dir_all(old).and_then(|()| symlink(&root, old));
        match linked {
            Ok(()) => m
                .did
                .push(format!("{}: a link to {}", old.display(), root.display())),
            Err(why) => m
                .waits
                .push(format!("{}: not linked: {why}", old.display())),
        }
    }
}

pub struct RealBuilds<'a> {
    tools: PathBuf,
    repo: PathBuf,
    disk: &'a BuildsDisk,
    busy: Busy,
}

impl<'a> RealBuilds<'a> {
    pub fn of(tools: &Path, repo: &Path, disk: &'a BuildsDisk) -> RealBuilds<'a> {
        RealBuilds {
            tools: tools.to_path_buf(),
            repo: repo.to_path_buf(),
            disk,
            busy: Busy::of(&SweepWorld::here()),
        }
    }

    fn state(&self) -> PathBuf {
        DevHome::of(&self.tools).join("state")
    }

    fn open_on(mount: &Path) -> bool {
        !Command::new("lsof")
            .arg("-t")
            .arg(mount)
            .output()
            .is_ok_and(|out| out.stdout.is_empty())
    }

    fn told(cmd: &mut Command) -> Result<String, Error> {
        let out = cmd.output()?;
        let said = |bytes: &[u8]| String::from_utf8_lossy(bytes).trim().to_string();
        if out.status.success() {
            Ok(said(&out.stdout))
        } else {
            let err = said(&out.stderr);
            Err(Error::Failed(
                err.lines().last().unwrap_or("failed").to_string(),
            ))
        }
    }
}

impl BuildsWorld for RealBuilds<'_> {
    fn volume(&self) -> PathBuf {
        self.disk.mount().to_path_buf()
    }

    fn mounted(&self) -> bool {
        self.disk.mounted()
    }

    fn volume_in_use(&self) -> bool {
        Self::open_on(self.disk.mount())
    }

    fn held(&self, folder: &Path) -> bool {
        Busy::state_holds(&self.state(), folder) || self.busy.holds(folder)
    }

    fn runner_in_flight(&self) -> bool {
        Busy::runner_in_flight(&self.state())
    }

    fn remount(&self) -> Result<(), Error> {
        let mount = self.disk.mount();
        let info = Self::told(Command::new("diskutil").arg("info").arg(mount))?;
        let node = info
            .lines()
            .find_map(|line| line.trim().strip_prefix("Device Node:"))
            .map(str::trim)
            .ok_or_else(|| Error::Failed("diskutil info names no device".into()))?
            .to_string();
        Self::told(Command::new("diskutil").arg("unmount").arg(mount))?;
        Self::told(Command::new("diskutil").arg("mount").arg(&node)).map(|_| ())
    }

    fn detach_image(&self) -> Result<bool, Error> {
        if !self.disk.image_mounted() {
            return Ok(false);
        }
        if Self::open_on(self.disk.image_mount()) {
            return Err(Error::Waits(
                "in use, detached when its last build ends".into(),
            ));
        }
        self.disk.let_go()
    }

    fn add_worktree(&self, at: &Path) -> bool {
        Setup::quiet(
            Command::new("git")
                .arg("-C")
                .arg(&self.repo)
                .args(["worktree", "add", "-q", "--detach"])
                .arg(at)
                .arg("origin/main"),
        )
    }

    fn remove_worktree(&self, at: &Path) -> Result<(), Error> {
        Self::told(
            Command::new("git")
                .arg("-C")
                .arg(&self.repo)
                .args(["worktree", "remove"])
                .arg(at),
        )
        .map(|_| ())
    }

    fn worktrees(&self) -> Vec<PathBuf> {
        Setup::git(&self.repo, &["worktree", "list", "--porcelain"])
            .unwrap_or_default()
            .lines()
            .filter_map(|line| line.strip_prefix("worktree "))
            .map(PathBuf::from)
            .filter(|tree| tree.is_dir())
            .collect()
    }

    fn move_into(&self, from: &Path, to: &Path) -> bool {
        Setup::quiet(Command::new("mv").arg(from).arg(to))
    }

    fn compiler(&self) -> Option<PathBuf> {
        CompilerLimit::present(&self.tools)
    }
}

#[cfg(test)]
#[path = "tests/builds.rs"]
mod tests;
