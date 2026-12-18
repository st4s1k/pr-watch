use prw_dev::buildsdisk::BuildsDisk;
use prw_dev::cmds::targetsweep::{Real, TargetSweep};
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
    let disk = BuildsDisk::of(&dir.join("home")).with_volume(dir.join("volume"));
    let dev = tree(dir.join("work/dev"));
    assert_eq!(disk.mount(), dir.join("volume").as_path());
    assert_eq!(BuildsDisk::target_for(&dev), Some(dev.join("target")));
    assert_eq!(
        BuildsDisk::target_for(&dev.join("dev/board-window")),
        Some(dev.join("dev/board-window/target"))
    );
    assert_eq!(
        BuildsDisk::target_for(&dev.join("dev/../dev/board-window")),
        Some(dev.join("dev/board-window/target")),
        "a path with .. names the same crate"
    );
    fs::create_dir_all(dir.join("loose")).unwrap();
    assert_eq!(
        BuildsDisk::target_for(&dir.join("loose")),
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
        BuildsDisk::root_of(&named),
        Some(PathBuf::from("/w/dev/board-window"))
    );
    let mut joined = Command::new("cargo");
    joined
        .args(["run", "--manifest-path=board-window/Cargo.toml"])
        .current_dir("/w/dev");
    assert_eq!(
        BuildsDisk::root_of(&joined),
        Some(PathBuf::from("/w/dev/board-window"))
    );
    let mut plain = Command::new("cargo");
    plain.args(["test", "--doc"]).current_dir("/w");
    assert_eq!(BuildsDisk::root_of(&plain), Some(PathBuf::from("/w")));
}

#[test]
fn cargo_from_a_work_folder_gets_no_target_dir() {
    let dir = temp("no-target-dir");
    let disk = BuildsDisk::of(&dir.join("home")).with_volume(dir.join("volume"));
    let dev = tree(dir.join("work/dev"));
    assert!(!disk.mounted());
    let mut cargo = Command::new("cargo");
    cargo.arg("build").current_dir(&dev);
    disk.aim(&mut cargo);
    assert!(cargo.get_envs().all(|(key, _)| key != "CARGO_TARGET_DIR"));
    let _ = fs::remove_dir_all(&dir);
}

fn wanted(dir: &Path) -> BuildsDisk {
    let disk = BuildsDisk::of(&dir.join("home"));
    fs::create_dir_all(disk.want().parent().unwrap()).unwrap();
    fs::write(disk.want(), "").unwrap();
    disk
}

#[test]
fn a_build_start_waits_while_the_compact_is_wanted() {
    let dir = temp("want");
    let disk = wanted(&dir);
    let mut pauses = 0;
    let said = std::cell::RefCell::new(vec![]);
    let say = |line: &str| said.borrow_mut().push(line.to_string());
    disk.ready(Path::new("/w/prw-dev"), &say, || {
        pauses += 1;
        if pauses == 3 {
            fs::remove_file(disk.want()).unwrap();
        }
    });
    assert_eq!(pauses, 3);
    assert_eq!(
        said.into_inner(),
        [
            "  waits for the builds disk compact, then runs its cargo",
            "  waited its turn and now runs its cargo"
        ]
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn ready_emits_a_wait_span_for_builds_disk() {
    let dir = temp("want-span");
    let disk = wanted(&dir);
    let ((), lines) = crate::common::traced("builds-disk-wait", || {
        disk.ready(Path::new("/w/prw-dev"), &|_| {}, || {
            fs::remove_file(disk.want()).unwrap();
        });
    });
    let [wait] = lines.as_slice() else {
        panic!("expected one wait span, got: {lines:?}");
    };
    assert_eq!(wait.name, "wait");
    assert_eq!(wait.fields["for"], serde_json::json!("builds-disk"));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_stale_want_lets_the_build_go() {
    let dir = temp("stale-want");
    let disk = wanted(&dir);
    fs::File::options()
        .write(true)
        .open(disk.want())
        .unwrap()
        .set_modified(SystemTime::now() - Duration::from_hours(2))
        .unwrap();
    let mut pauses = 0;
    disk.ready(Path::new("/w/prw-dev"), &|_| {}, || {
        pauses += 1;
        fs::remove_file(disk.want()).unwrap();
    });
    assert_eq!(pauses, 0, "a runner never waits forever");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_program_that_runs_from_the_disk_never_waits() {
    let dir = temp("own-want");
    let disk = wanted(&dir);
    let mut pauses = 0;
    disk.ready(
        &disk.mount().join("dev/target/debug/deps/all"),
        &|_| {},
        || {
            pauses += 1;
            fs::remove_file(disk.want()).unwrap();
        },
    );
    assert_eq!(pauses, 0, "it holds the disk the compact waits for");
    let _ = fs::remove_dir_all(&dir);
}

struct Attached(PathBuf);

impl Attached {
    fn detach(&self, force: bool) -> bool {
        let mut hdiutil = Command::new("/usr/bin/hdiutil");
        hdiutil.arg("detach").arg(&self.0);
        if force {
            hdiutil.arg("-force");
        }
        hdiutil.output().is_ok_and(|out| out.status.success())
    }
}

impl Drop for Attached {
    fn drop(&mut self) {
        for _ in 0..5 {
            if self.detach(false) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
        self.detach(true);
    }
}

#[test]
#[cfg_attr(
    not(target_os = "macos"),
    ignore = "macOS only: hdiutil makes the disk"
)]
fn the_used_space_of_a_disk_larger_than_the_main_disks_free_room_is_its_own() {
    let dir = temp("real-readings");
    let home = dir.join("home");
    let disk = BuildsDisk::of(&home).with_volume(dir.join("volume"));
    let image = home.join(".pr-watch-dev/prw-builds.sparseimage");
    fs::create_dir_all(image.parent().unwrap()).unwrap();
    let made = Command::new("/usr/bin/hdiutil")
        .args(["create", "-type", "SPARSE", "-fs", "APFS", "-size", "4000g"])
        .args(["-volname", "prw-builds-test"])
        .arg(&image)
        .output()
        .unwrap();
    assert!(made.status.success(), "{made:?}");
    disk.attach().unwrap();
    fs::write(disk.image_mount().join(".metadata_never_index"), "").unwrap();
    let attached = Attached(disk.image_mount().to_path_buf());
    let mount = disk.image_mount().to_path_buf();
    let big = disk.image_mount().join("big");
    fs::write(&big, vec![1u8; 300_000_000]).unwrap();
    fs::File::open(&big).unwrap().sync_all().unwrap();
    fs::remove_file(&big).unwrap();
    assert!(disk.image_mounted());
    let image_gb = disk.image_gb();
    assert!(
        image_gb > 0.3,
        "the image keeps what was deleted: {image_gb}"
    );
    let used = prw_dev::diskfull::DiskFull::used_gb(disk.image_mount());
    assert!(used > 0.0, "the volume reports its own used space: {used}");
    let waste = disk.waste_gb();
    assert!(
        waste > 0.2,
        "the deleted 0.3 GB is waste, whatever the main disk has free: {waste} of {image_gb} GB"
    );
    let tools = dir.join("clone/dev");
    fs::create_dir_all(tools.join("state")).unwrap();
    TargetSweep::net_at(&Real { disk }, &tools, &[dir.join("work")]);
    let said = fs::read_to_string(tools.join("state/queue.log")).unwrap_or_default();
    assert!(
        !said.contains("compact"),
        "0.3 GB of waste leaves no compact line on {}: {said}",
        mount.display()
    );
    drop(attached);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn each_work_folder_builds_in_its_own_target_tools_workers_too() {
    let dir = temp("own");
    let mut targets = Vec::new();
    for name in ["tools", "tools-2", "tools-11"] {
        let root = tree(dir.join("work").join(name));
        let target = BuildsDisk::target_for(&root.join("dev/board-window"));
        assert_eq!(target, Some(root.join("dev/board-window/target")), "{name}");
        targets.push(target);
    }
    targets.dedup();
    assert_eq!(targets.len(), 3);
    let _ = fs::remove_dir_all(&dir);
}

fn fake_hdiutil(dir: &Path, body: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let script = dir.join("hdiutil");
    fs::write(&script, format!("#!/bin/sh\n{body}\n")).unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    script
}

fn disk_with_image(dir: &Path, megabytes: usize, body: &str) -> BuildsDisk {
    let home = dir.join("home");
    let disk = BuildsDisk::of(&home).with_hdiutil(fake_hdiutil(dir, body));
    let image = home.join(".pr-watch-dev/prw-builds.sparseimage");
    fs::create_dir_all(image.parent().unwrap()).unwrap();
    fs::write(&image, vec![1u8; megabytes * 1_000_000]).unwrap();
    disk
}

#[test]
fn compact_with_no_shrink_reports_zero_given_back() {
    let dir = temp("noshrink");
    let disk = disk_with_image(&dir, 8, "exit 0");
    let report = disk.compact_again().unwrap();
    assert_eq!(report.given_back_gb(), 0.0);
    assert!(report.compact_err.is_none());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn compact_shrink_reports_reclaimed_gb() {
    let dir = temp("shrink");
    let image = dir.join("home/.pr-watch-dev/prw-builds.sparseimage");
    let body = format!("[ \"$1\" = compact ] && : > {}\nexit 0", image.display());
    let disk = disk_with_image(&dir, 20, &body);
    let report = disk.compact_again().unwrap();
    assert!(report.given_back_gb() > 0.015, "{}", report.given_back_gb());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn compact_failure_returns_two_stderr_lines_and_still_attaches() {
    let dir = temp("compactfail");
    let body =
        "if [ \"$1\" = compact ]; then printf 'noise\\nfirst\\nsecond\\n' >&2; exit 1; fi\nexit 0";
    let disk = disk_with_image(&dir, 1, body);
    let report = disk.attach().unwrap();
    let err = report.compact_err.unwrap();
    assert!(err.contains("first; second"), "{err}");
    assert!(!err.contains("noise"), "{err}");
    let again = disk.compact_again().unwrap_err().to_string();
    assert!(again.contains("first; second"), "{again}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn busy_detach_falls_back_to_force_detach() {
    let dir = temp("busy");
    let body = "if [ \"$1\" = detach ] && [ \"$2\" != -force ]; then echo 'Resource busy' >&2; exit 1; fi\nexit 0";
    let disk = disk_with_image(&dir, 1, body);
    let report = disk.compact_again().unwrap();
    assert!(report.forced_detach);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn recreate_detaches_with_force_removes_image_and_rebuilds() {
    let dir = temp("recreate");
    let log = dir.join("hdiutil.log");
    let image = dir.join("home/.pr-watch-dev/prw-builds.sparseimage");
    let body = format!(
        "echo \"$*\" >> {log}\n\
         if [ \"$1\" = detach ] && [ \"$2\" != -force ]; then echo 'Resource busy' >&2; exit 1; fi\n\
         if [ \"$1\" = create ]; then : > {image}; fi\n\
         exit 0",
        log = log.display(),
        image = image.display()
    );
    let disk = disk_with_image(&dir, 20, &body);
    let report = disk.recreate().unwrap();
    assert!(report.rebuilt);
    assert!(report.forced_detach);
    assert!(report.compact_err.is_none());
    assert!(report.given_back_gb() > 0.015, "{}", report.given_back_gb());
    assert!(disk.image_gb() < 0.001, "{}", disk.image_gb());
    assert!(disk.image_mount().join(".fseventsd/no_log").is_file());
    let calls = fs::read_to_string(&log).unwrap();
    assert!(calls.contains("detach -force "), "{calls}");
    assert!(calls.contains("create -type SPARSE "), "{calls}");
    assert!(calls.contains("-size 60g "), "{calls}");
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
        BuildsDisk::session_target("build", &tools2_dev, &work, "tools", "tools", true),
        Some(work.join("tools-2/target"))
    );
    assert_eq!(
        BuildsDisk::session_target("build", &clone, &work, "dev", "fix", true),
        Some(work.join("dev/target"))
    );
    assert_eq!(
        BuildsDisk::session_target("fix", &clone, &work, "bugs", "bugfix", true),
        Some(work.join("bugfix/target"))
    );
    assert_eq!(
        BuildsDisk::session_target("doctor", &tools2_dev, &work, "tools", "tools", true),
        None
    );
    assert_eq!(
        BuildsDisk::session_target("groom", &clone, &work, "dev", "fix", true),
        None
    );
    assert_eq!(
        BuildsDisk::session_target("build", &clone, &work, "dev", "fix", false),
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
