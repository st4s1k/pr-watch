use prw_dev::cmds::devsetup::builds::{BuildsPart, BuildsWorld, Moved};
use prw_dev::cmds::devsetup::compilers::CompilerLimit;
use prw_dev::cmds::devsetup::folders::FOLDERS;
use prw_dev::error::Error;
use std::cell::RefCell;
use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};

struct Fake {
    volume: PathBuf,
    mounted: bool,
    volume_in_use: bool,
    held: RefCell<Vec<PathBuf>>,
    in_flight: bool,
    state: PathBuf,
    trees: RefCell<Vec<PathBuf>>,
    calls: RefCell<Vec<String>>,
    compiler: Option<PathBuf>,
}

impl Fake {
    fn on(dir: &Path) -> Fake {
        let volume = dir.join("volume");
        fs::create_dir_all(&volume).unwrap();
        Fake {
            volume,
            mounted: true,
            volume_in_use: false,
            held: RefCell::new(vec![]),
            in_flight: false,
            state: dir.join("state"),
            trees: RefCell::new(vec![]),
            calls: RefCell::new(vec![]),
            compiler: Some(dir.join("bin/prw-cargo-slot")),
        }
    }

    fn tree(&self, at: &Path) {
        fs::create_dir_all(at).unwrap();
        fs::write(at.join(".git"), "gitdir: elsewhere\n").unwrap();
        self.trees.borrow_mut().push(at.to_path_buf());
    }

    fn root(&self) -> PathBuf {
        self.volume.join("pr-watch-work.noindex")
    }

    fn called(&self, what: &str) -> bool {
        self.calls.borrow().iter().any(|c| c == what)
    }
}

impl BuildsWorld for Fake {
    fn volume(&self) -> PathBuf {
        self.volume.clone()
    }

    fn mounted(&self) -> bool {
        self.mounted
    }

    fn volume_in_use(&self) -> bool {
        self.volume_in_use
    }

    fn held(&self, folder: &Path) -> bool {
        self.held.borrow().iter().any(|h| folder.starts_with(h))
    }

    fn runner_in_flight(&self) -> bool {
        self.in_flight
    }

    fn remount(&self) -> Result<(), Error> {
        self.calls.borrow_mut().push("remount".into());
        Ok(())
    }

    fn state_dir(&self) -> PathBuf {
        self.state.clone()
    }

    fn add_worktree(&self, at: &Path) -> bool {
        self.calls
            .borrow_mut()
            .push(format!("add {}", at.display()));
        self.tree(at);
        true
    }

    fn remove_worktree(&self, at: &Path) -> Result<(), Error> {
        self.calls
            .borrow_mut()
            .push(format!("remove {}", at.display()));
        fs::remove_dir_all(at)?;
        self.trees.borrow_mut().retain(|t| t != at);
        Ok(())
    }

    fn worktrees(&self) -> Vec<PathBuf> {
        self.trees.borrow().clone()
    }

    fn move_into(&self, from: &Path, to: &Path) -> bool {
        fs::rename(from, to.join(from.file_name().unwrap())).is_ok()
    }

    fn compiler(&self) -> Option<PathBuf> {
        self.compiler.clone()
    }
}

fn space(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("prw-builds-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("ws")).unwrap();
    fs::canonicalize(dir).unwrap()
}

fn old_with(dir: &Path, w: &Fake, names: &[&str]) -> (PathBuf, PathBuf) {
    let old = dir.join("ws/pr-watch-work.noindex");
    let work = dir.join("ws/pr-watch-work");
    fs::create_dir_all(&old).unwrap();
    symlink(&old, &work).unwrap();
    for name in names {
        w.tree(&old.join(name));
    }
    (work, old)
}

fn gone(dir: &Path) {
    for entry in fs::read_dir(dir.join("volume"))
        .into_iter()
        .flatten()
        .flatten()
    {
        let _ = fs::set_permissions(entry.path(), fs::Permissions::from_mode(0o755));
    }
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_mounted_volume_gets_its_marks_root_link_and_compiler_config_and_a_second_run_changes_nothing()
{
    let dir = space("fresh");
    let w = Fake::on(&dir);
    let events = w.volume.join(".fseventsd");
    fs::create_dir_all(&events).unwrap();
    fs::set_permissions(&events, fs::Permissions::from_mode(0o555)).unwrap();
    let refused = fs::write(events.join("probe"), b"").is_err();
    if !refused {
        fs::remove_file(events.join("probe")).unwrap();
        eprintln!("partly run: this user is not refused by a file mode");
    }
    let work = dir.join("ws/pr-watch-work");
    let part = BuildsPart { w: &w, work: &work };

    let first = part.setup();
    let root = w.root();
    assert!(first.waits.is_empty(), "{first:?}");
    assert!(w.volume.join(".fseventsd/no_log").is_file(), "{first:?}");
    assert!(w.volume.join(".metadata_never_index").is_file());
    if refused {
        assert!(
            w.volume.join(".fseventsd-was").is_dir(),
            "the folder macOS owns is put aside, not deleted"
        );
    }
    assert!(w.called("remount"));
    let config = fs::read_to_string(CompilerLimit::config_in(&root)).unwrap();
    assert!(config.contains("prw-cargo-slot"), "{config}");
    assert_eq!(fs::read_link(&work).unwrap(), root);
    for name in FOLDERS {
        assert!(root.join(name).join(".git").exists(), "{name}");
    }

    let calls = w.calls.borrow().len();
    let second = part.setup();
    assert_eq!(
        second,
        Moved {
            did: vec![format!("there at {}", root.display())],
            waits: vec![],
        }
    );
    assert_eq!(w.calls.borrow().len(), calls);
    gone(&dir);
}

#[test]
fn an_unmounted_volume_moves_nothing() {
    let dir = space("unmounted");
    let mut w = Fake::on(&dir);
    w.mounted = false;
    let (work, old) = old_with(&dir, &w, &["dev"]);
    let moved = BuildsPart { w: &w, work: &work }.setup();
    assert!(moved.did.is_empty(), "{moved:?}");
    assert_eq!(moved.waits.len(), 1, "{moved:?}");
    assert!(moved.waits[0].contains("not mounted"), "{moved:?}");
    assert_eq!(fs::read_link(&work).unwrap(), old);
    assert!(old.join("dev/.git").exists());
    assert_eq!(fs::read_dir(&w.volume).unwrap().count(), 0);
    assert!(w.calls.borrow().is_empty());
    gone(&dir);
}

#[test]
fn idle_lane_folders_go_to_the_volume_and_a_held_hand_build_stays_until_it_ends() {
    let dir = space("drain");
    let w = Fake::on(&dir);
    let (work, old) = old_with(&dir, &w, &["dev", "bugs", "an-item"]);
    fs::write(old.join("notes.txt"), "kept").unwrap();
    w.held.borrow_mut().push(old.join("an-item"));
    let part = BuildsPart { w: &w, work: &work };

    let moved = part.setup();
    let root = w.root();
    assert_eq!(fs::read_link(&work).unwrap(), root, "{moved:?}");
    for name in ["dev", "bugs"] {
        assert_eq!(
            fs::read_link(old.join(name)).unwrap(),
            root.join(name),
            "a loop that started before the link moved finds the new folder"
        );
    }
    assert!(old.join("an-item/.git").exists(), "the hand build stays");
    assert!(!old.is_symlink() && old.join("notes.txt").exists());
    assert!(root.join("dev/.git").exists() && root.join("bugs/.git").exists());

    w.held.borrow_mut().clear();
    w.trees.borrow_mut().retain(|t| !t.ends_with("an-item"));
    fs::remove_dir_all(old.join("an-item")).unwrap();
    let net = part.moves();
    assert_eq!(fs::read_link(&old).unwrap(), root, "{net:?}");
    assert_eq!(fs::read_to_string(root.join("notes.txt")).unwrap(), "kept");
    gone(&dir);
}

#[test]
fn a_runner_in_flight_keeps_the_link_and_its_old_folders() {
    let dir = space("in-flight");
    let mut w = Fake::on(&dir);
    w.in_flight = true;
    let (work, old) = old_with(&dir, &w, &["dev", "bugs"]);
    let moved = BuildsPart { w: &w, work: &work }.setup();
    assert_eq!(fs::read_link(&work).unwrap(), old, "{moved:?}");
    assert!(old.join("dev/.git").exists() && old.join("bugs/.git").exists());
    assert!(
        w.root().join("dev/.git").exists(),
        "made anew, waits for the link"
    );
    assert!(!moved.waits.is_empty(), "{moved:?}");
    gone(&dir);
}

#[test]
fn a_held_lane_folder_keeps_the_link() {
    let dir = space("held-lane");
    let w = Fake::on(&dir);
    let (work, old) = old_with(&dir, &w, &["dev", "bugs"]);
    w.held.borrow_mut().push(old.join("bugs"));
    let moved = BuildsPart { w: &w, work: &work }.setup();
    assert_eq!(fs::read_link(&work).unwrap(), old, "{moved:?}");
    assert!(old.join("dev/.git").exists() && old.join("bugs/.git").exists());
    gone(&dir);
}

#[test]
fn a_volume_in_use_gets_its_no_log_without_a_remount() {
    let dir = space("in-use");
    let mut w = Fake::on(&dir);
    w.volume_in_use = true;
    let work = dir.join("ws/pr-watch-work");
    let moved = BuildsPart { w: &w, work: &work }.setup();
    assert!(w.volume.join(".fseventsd/no_log").is_file());
    assert!(!w.called("remount"));
    assert!(
        moved.did.iter().any(|l| l.contains("next mount")),
        "{moved:?}"
    );
    gone(&dir);
}

#[test]
fn setup_removes_the_compact_marks_the_image_left_in_state() {
    let dir = space("marks");
    let w = Fake::on(&dir);
    fs::create_dir_all(&w.state).unwrap();
    let marks = [
        "builds-compact.want",
        "builds-compacted.at",
        "builds-compact.at",
        "builds-compact.failed",
        "builds-compact.stuck",
        "builds-skip-said.at",
    ];
    for mark in marks {
        fs::write(w.state.join(mark), "1").unwrap();
    }
    fs::write(w.state.join("target-net.failed"), "kept").unwrap();
    let work = dir.join("ws/pr-watch-work");
    let part = BuildsPart { w: &w, work: &work };

    let first = part.setup();
    for mark in marks {
        assert!(!w.state.join(mark).exists(), "{mark}: {first:?}");
    }
    assert!(w.state.join("target-net.failed").is_file());

    let second = part.setup();
    assert_eq!(second.did, [format!("there at {}", w.root().display())]);
    gone(&dir);
}

#[test]
fn an_unmounted_volume_still_loses_the_compact_marks() {
    let dir = space("marks-unmounted");
    let mut w = Fake::on(&dir);
    w.mounted = false;
    fs::create_dir_all(&w.state).unwrap();
    fs::write(w.state.join("builds-compact.want"), "").unwrap();
    let work = dir.join("ws/pr-watch-work");
    BuildsPart { w: &w, work: &work }.setup();
    assert!(!w.state.join("builds-compact.want").exists());
    gone(&dir);
}
