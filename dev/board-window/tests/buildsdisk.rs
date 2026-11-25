use prw_dev::buildsdisk::BuildsDisk;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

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
fn each_crate_of_a_work_folder_builds_in_its_twin_on_the_builds_disk() {
    let dir = temp("twin");
    let disk = BuildsDisk::of(&dir.join("home"));
    let mount = dir.join("home/.pr-watch-dev/prw-builds");
    let dev = tree(dir.join("work/dev"));
    assert_eq!(disk.mount(), mount.as_path());
    assert_eq!(disk.target_for(&dev), Some(mount.join("dev/target")));
    assert_eq!(
        disk.target_for(&dev.join("dev/board-window")),
        Some(mount.join("dev/dev/board-window/target"))
    );
    assert_eq!(
        disk.target_for(&dev.join("dev/../dev/board-window")),
        Some(mount.join("dev/dev/board-window/target")),
        "a path with .. names the same crate"
    );
    assert_eq!(disk.twin(&dev), mount.join("dev"));
    fs::create_dir_all(dir.join("loose")).unwrap();
    assert_eq!(
        disk.target_for(&dir.join("loose")),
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
fn a_disk_not_mounted_leaves_cargo_where_it_built() {
    let dir = temp("unmounted");
    let disk = BuildsDisk::of(&dir.join("home"));
    let dev = tree(dir.join("work/dev"));
    assert!(!disk.mounted());
    let mut cargo = Command::new("cargo");
    cargo.arg("build").current_dir(&dev);
    disk.aim(&mut cargo);
    assert!(cargo.get_envs().all(|(key, _)| key != "CARGO_TARGET_DIR"));
    let _ = fs::remove_dir_all(&dir);
}
