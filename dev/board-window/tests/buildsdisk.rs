use prw_dev::buildsdisk::BuildsDisk;
use prw_dev::warmseed::{RealSeed, SeedCandidate, SeedWorld, WarmSeed};
use std::cell::{Cell, RefCell};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("buildsdisk-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::canonicalize(dir).unwrap()
}

fn tree(at: PathBuf) -> PathBuf {
    fs::create_dir_all(at.join("dev/board-window")).unwrap();
    fs::write(at.join(".git"), "gitdir: elsewhere\n").unwrap();
    at
}

#[test]
fn each_crate_of_a_work_folder_builds_in_its_own_target() {
    let dir = temp("plain");
    let disk = BuildsDisk::here().with_volume(dir.join("volume"));
    let dev = tree(dir.join("work/dev"));
    assert_eq!(disk.mount(), dir.join("volume").as_path());
    assert_eq!(WarmSeed::target_for(&dev), Some(dev.join("target")));
    assert_eq!(
        WarmSeed::target_for(&dev.join("dev/board-window")),
        Some(dev.join("dev/board-window/target"))
    );
    assert_eq!(
        WarmSeed::target_for(&dev.join("dev/../dev/board-window")),
        Some(dev.join("dev/board-window/target")),
        "a path with .. names the same crate"
    );
    fs::create_dir_all(dir.join("loose")).unwrap();
    assert_eq!(
        WarmSeed::target_for(&dir.join("loose")),
        None,
        "no git folder above it: it builds where it did"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_crate_is_the_manifests_folder_else_the_commands_folder() {
    let mut named = Command::new("cargo");
    named
        .args([
            "nextest",
            "run",
            "--manifest-path",
            "/w/dev/board-window/Cargo.toml",
        ])
        .current_dir("/w");
    assert_eq!(
        WarmSeed::root_of(&named),
        Some(PathBuf::from("/w/dev/board-window"))
    );
    let mut joined = Command::new("cargo");
    joined
        .args(["run", "--manifest-path=board-window/Cargo.toml"])
        .current_dir("/w/dev");
    assert_eq!(
        WarmSeed::root_of(&joined),
        Some(PathBuf::from("/w/dev/board-window"))
    );
    let mut plain = Command::new("cargo");
    plain.args(["test", "--doc"]).current_dir("/w");
    assert_eq!(WarmSeed::root_of(&plain), Some(PathBuf::from("/w")));
}

#[test]
fn cargo_from_a_work_folder_gets_no_target_dir() {
    let dir = temp("no-target-dir");
    let disk = BuildsDisk::here().with_volume(dir.join("volume"));
    let dev = tree(dir.join("work/dev"));
    assert!(!disk.mounted());
    let mut cargo = Command::new("cargo");
    cargo.arg("build").current_dir(&dev);
    WarmSeed::seed_cmd(&cargo);
    assert!(cargo.get_envs().all(|(key, _)| key != "CARGO_TARGET_DIR"));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn each_work_folder_builds_in_its_own_target_tools_workers_too() {
    let dir = temp("own");
    let mut targets = Vec::new();
    for name in ["tools", "tools-2", "tools-11"] {
        let root = tree(dir.join("work").join(name));
        let target = WarmSeed::target_for(&root.join("dev/board-window"));
        assert_eq!(target, Some(root.join("dev/board-window/target")), "{name}");
        targets.push(target);
    }
    targets.dedup();
    assert_eq!(targets.len(), 3);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn session_target_maps_worktrees_and_lane_folders_for_runner_sessions() {
    let dir = temp("session-target");
    let work = dir.join("work");
    let clone = dir.join("clone");
    let tools2_dev = tree(work.join("tools-2")).join("dev");
    fs::create_dir_all(&clone).unwrap();

    assert_eq!(
        WarmSeed::session_target("build", &tools2_dev, &work, "tools", "tools", true),
        Some(work.join("tools-2/target"))
    );
    assert_eq!(
        WarmSeed::session_target("build", &clone, &work, "dev", "fix", true),
        Some(work.join("dev/target"))
    );
    assert_eq!(
        WarmSeed::session_target("fix", &clone, &work, "bugs", "bugfix", true),
        Some(work.join("bugfix/target"))
    );
    assert_eq!(
        WarmSeed::session_target("doctor", &tools2_dev, &work, "tools", "tools", true),
        None
    );
    assert_eq!(
        WarmSeed::session_target("groom", &clone, &work, "dev", "fix", true),
        None
    );
    assert_eq!(
        WarmSeed::session_target("build", &clone, &work, "dev", "fix", false),
        None
    );
    let _ = fs::remove_dir_all(&dir);
}

struct FakeSeed {
    rustc: Option<String>,
    busy: Vec<PathBuf>,
    fail_clone: bool,
    clones: Cell<u32>,
    said: RefCell<Vec<String>>,
    main_disk: Vec<PathBuf>,
}

impl FakeSeed {
    fn new(rustc: &str) -> FakeSeed {
        FakeSeed {
            rustc: Some(rustc.to_string()),
            busy: vec![],
            fail_clone: false,
            clones: Cell::new(0),
            said: RefCell::new(vec![]),
            main_disk: vec![],
        }
    }
}

impl SeedWorld for FakeSeed {
    fn busy(&self, path: &Path) -> bool {
        self.busy.iter().any(|b| b == path)
    }

    fn rustc(&self) -> Option<String> {
        self.rustc.clone()
    }

    fn clone_dir(&self, from: &Path, to: &Path) -> bool {
        self.clones.set(self.clones.get() + 1);
        if self.fail_clone {
            let _ = fs::create_dir_all(to.join("debug"));
            let _ = fs::write(to.join("debug/partial"), "cut");
            return false;
        }
        RealSeed::clone_apfs(from, to)
            || Command::new("/bin/cp")
                .args(["-R", "-p"])
                .arg(from)
                .arg(to)
                .status()
                .is_ok_and(|s| s.success())
    }

    fn say(&self, line: &str) {
        self.said.borrow_mut().push(line.to_string());
    }

    fn same_volume(&self, a: &Path, b: &Path) -> bool {
        let main = |path: &Path| self.main_disk.iter().any(|m| path.starts_with(m));
        main(a) == main(b)
    }
}

fn rustc_json(version: &str) -> String {
    serde_json::json!({
        "outputs": {
            "1": { "stdout": version }
        }
    })
    .to_string()
}

fn warm_target(at: &Path, rustc: &str, mtime: SystemTime) {
    let fp = at.join("debug/.fingerprint/dep-1/lib-dep");
    fs::create_dir_all(fp.parent().unwrap()).unwrap();
    fs::write(&fp, "fp").unwrap();
    fs::write(at.join(".rustc_info.json"), rustc_json(rustc)).unwrap();
    fs::write(at.join("sweep.timestamp"), "old").unwrap();
    for path in [&fp, &at.join(".rustc_info.json"), at] {
        let _ = fs::File::options()
            .write(true)
            .open(path)
            .and_then(|f| f.set_modified(mtime));
    }
}

#[test]
fn warm_seed_clones_with_mtimes_drops_stamp_and_skips_second_call() {
    let dir = temp("warm-seed");
    let builds = dir.join("builds");
    let old_time = SystemTime::now() - Duration::from_secs(600);
    let seed = builds.join("dev/target");
    warm_target(&seed, "rustc 1.99.1 (abc 2026-10-13)", old_time);
    let expected_mtime = fs::metadata(seed.join("debug/.fingerprint/dep-1/lib-dep"))
        .unwrap()
        .modified()
        .unwrap();

    let dest = builds.join("tools/target");
    fs::create_dir_all(&dest).unwrap();
    let candidates = WarmSeed::candidates_in(&builds, Path::new("target"), "tools", None);
    let world = FakeSeed::new("rustc 1.99.1 (abc 2026-10-13)");

    assert!(WarmSeed::seed(&world, &dest, "tools", &candidates));
    assert_eq!(world.clones.get(), 1);
    let copied_mtime = fs::metadata(dest.join("debug/.fingerprint/dep-1/lib-dep"))
        .unwrap()
        .modified()
        .unwrap();
    assert_eq!(copied_mtime, expected_mtime);
    assert!(!dest.join("sweep.timestamp").exists());
    let said = world.said.borrow().clone();
    assert_eq!(said.len(), 1);
    assert!(
        said[0].starts_with("tools starts warm from dev, "),
        "{said:?}"
    );

    assert!(!WarmSeed::seed(&world, &dest, "tools", &candidates));
    assert_eq!(world.clones.get(), 1);
    assert_eq!(world.said.borrow().len(), 1);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn warm_seed_skips_busy_and_other_rustc_and_skips_when_none_left() {
    let dir = temp("warm-pick");
    let builds = dir.join("builds");
    let now = SystemTime::now();
    warm_target(
        &builds.join("busy-one/target"),
        "rustc 1.99.1",
        now - Duration::from_secs(10),
    );
    warm_target(
        &builds.join("other-rustc/target"),
        "rustc 1.98.0",
        now - Duration::from_secs(20),
    );
    warm_target(
        &builds.join("good-one/target"),
        "rustc 1.99.1",
        now - Duration::from_secs(30),
    );
    warm_target(
        &builds.join("stale.gone/target"),
        "rustc 1.99.1",
        now - Duration::from_secs(5),
    );

    let dest = builds.join("tools/target");
    let candidates = WarmSeed::candidates_in(&builds, Path::new("target"), "tools", None);
    let mut world = FakeSeed::new("rustc 1.99.1");
    world.busy.push(builds.join("busy-one"));

    assert!(WarmSeed::seed(&world, &dest, "tools", &candidates));
    assert!(
        world.said.borrow()[0].starts_with("tools starts warm from good-one, "),
        "{:?}",
        world.said.borrow()
    );

    let dest2 = builds.join("tools-2/target");
    world.busy.push(builds.join("good-one"));
    assert!(!WarmSeed::seed(&world, &dest2, "tools-2", &candidates));
    assert!(!dest2.exists());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn warm_seed_cleans_up_on_midway_clone_failure() {
    let dir = temp("warm-fail");
    let builds = dir.join("builds");
    warm_target(
        &builds.join("dev/target"),
        "rustc 1.99.1",
        SystemTime::now() - Duration::from_secs(60),
    );
    let dest = builds.join("tools/target");
    let leftover = builds.join("tools/target.seeding-99999");
    fs::create_dir_all(&leftover).unwrap();

    let candidates = vec![SeedCandidate {
        target: builds.join("dev/target"),
        label: "dev".to_string(),
        check_busy: vec![builds.join("dev")],
    }];
    let mut world = FakeSeed::new("rustc 1.99.1");
    world.fail_clone = true;

    assert!(!WarmSeed::seed(&world, &dest, "tools", &candidates));
    assert!(!dest.exists());
    assert!(!leftover.exists());
    assert!(world.said.borrow().is_empty());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_main_disk_target_never_seeds_a_target_on_the_volume() {
    let dir = temp("warm-volume");
    let clone = dir.join("clone");
    let work = dir.join("volume/work");
    warm_target(
        &clone.join("target"),
        "rustc 1.99.1",
        SystemTime::now() - Duration::from_secs(10),
    );
    fs::create_dir_all(clone.join("dev")).unwrap();
    let fresh = tree(work.join("tools"));
    let candidates = WarmSeed::hand_candidates(&fresh, &clone.join("dev"), Path::new("target"));
    let mut world = FakeSeed::new("rustc 1.99.1");
    world.main_disk.push(clone.clone());

    assert!(!WarmSeed::seed(
        &world,
        &fresh.join("target"),
        "tools",
        &candidates
    ));
    assert_eq!(world.clones.get(), 0);
    assert!(!fresh.join("target").exists());
    let _ = fs::remove_dir_all(&dir);
}
