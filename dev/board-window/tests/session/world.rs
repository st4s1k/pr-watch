use prw_dev::session::flags::Flags;
use prw_dev::session::sessions::Sessions;
use prw_dev::session::state::SessionState;
use prw_dev::session::world::Real;
use std::fs;
use std::path::Path;

#[test]
fn a_lane_given_by_the_caller_asks_its_plan_settings() {
    let tools = Path::new("/t/dev");
    let w = Real::at(
        tools,
        tools,
        Flags {
            lane: Some("bugs".to_string()),
            pauses: Some(String::new()),
            ..Flags::default()
        },
    );
    let asked = w.asked("plan", &["--stage", "plan", "--size", "M"]);
    assert_eq!((asked[0].as_str(), w.pauses.as_str()), ("bugs", ""));
}

#[test]
fn a_held_lock_given_by_the_caller_takes_no_runner_pause() {
    let tools = Path::new("/t/dev");
    let lock = "/t/state/.ship.lock";
    let w = Real::at(
        tools,
        tools,
        Flags {
            held: Some(lock.to_string()),
            ..Flags::default()
        },
    );
    assert_eq!((w.held.as_str(), w.pauses.as_str()), (lock, ""));
}

fn git_in(dir: &Path, args: &[&str]) -> String {
    let out = std::process::Command::new("git")
        .arg("-C")
        .arg(dir)
        .args([
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@t",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.hooksPath=/dev/null",
        ])
        .args(args)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}");
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

#[test]
fn a_ready_cloud_tip_points_the_branch_at_the_parent_and_leaves_the_folders_branch() {
    let base = std::env::temp_dir().join(format!("prw-cloud-tip-{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    let (origin, clone) = (base.join("origin"), base.join("clone"));
    fs::create_dir_all(&origin).unwrap();
    git_in(&origin, &["init", "-q", "-b", "main"]);
    git_in(&origin, &["commit", "-q", "--allow-empty", "-m", "base"]);
    git_in(&origin, &["checkout", "-q", "-b", "cloud/lane/item"]);
    git_in(&origin, &["commit", "-q", "--allow-empty", "-m", "work"]);
    git_in(
        &origin,
        &["commit", "-q", "--allow-empty", "-m", "Item\n\nREADY"],
    );
    let parent = git_in(&origin, &["rev-parse", "HEAD~1"]);
    git_in(&origin, &["checkout", "-q", "main"]);
    git_in(&base, &["clone", "-q", origin.to_str().unwrap(), "clone"]);
    let tools = clone.join("dev");
    let w = Real::at(&tools, &clone, Flags::default());
    let tip = w.cloud_tip("cloud/lane/item").unwrap();
    assert_eq!(tip.0, parent);
    assert_eq!(git_in(&clone, &["branch", "--show-current"]), "main");
    assert_eq!(git_in(&clone, &["rev-parse", "cloud/lane/item"]), parent);
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn a_compact_want_the_image_left_behind_holds_no_session_start() {
    let dir = std::env::temp_dir().join(format!("prw-stale-want-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("state")).unwrap();
    fs::write(dir.join("state/builds-compact.want"), "").unwrap();
    let w = Real::at(
        &dir,
        &dir,
        Flags {
            pauses: Some("tools".to_string()),
            ..Flags::default()
        },
    );
    assert_eq!(w.mac_wait(), None);
    let _ = fs::remove_dir_all(&dir);
}
