use prw_dev::ship::prw::Prw;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, SystemTime};

fn git(at: &Path, args: &[&str]) {
    let done = Command::new("git")
        .arg("-C")
        .arg(at)
        .args(["-c", "user.name=t", "-c", "user.email=t@t"])
        .args(["-c", "core.hooksPath=/dev/null"])
        .args(args)
        .output()
        .unwrap();
    assert!(done.status.success(), "git {args:?}: {done:?}");
}

#[test]
fn a_link_that_points_nowhere_gives_the_main_checkouts_built_prw() {
    let dir =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("prwpath-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let (home, main, build) = (dir.join("home"), dir.join("main"), dir.join("build"));
    fs::create_dir_all(home.join(".local/bin")).unwrap();
    fs::create_dir_all(main.join("bin")).unwrap();
    symlink(dir.join("gone/prw"), home.join(".local/bin/prw")).unwrap();
    git(&main, &["init", "-q"]);
    git(&main, &["commit", "-q", "--allow-empty", "-m", "start"]);
    git(&main, &["worktree", "add", "-q", build.to_str().unwrap()]);
    fs::create_dir_all(build.join("dev")).unwrap();
    fs::write(main.join("bin/ticket-workflow"), "").unwrap();

    let found = Prw::path_in(&home, &build.join("dev"));

    assert_eq!(
        fs::canonicalize(found).unwrap(),
        fs::canonicalize(main.join("bin/ticket-workflow")).unwrap()
    );
}

#[test]
fn a_newer_installed_prw_beats_an_older_checkout_binary() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("prwpath-newer-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let (home, main, build) = (dir.join("home"), dir.join("main"), dir.join("build"));
    fs::create_dir_all(home.join(".local/bin")).unwrap();
    fs::create_dir_all(main.join("bin")).unwrap();
    git(&main, &["init", "-q"]);
    git(&main, &["commit", "-q", "--allow-empty", "-m", "start"]);
    git(&main, &["worktree", "add", "-q", build.to_str().unwrap()]);
    fs::create_dir_all(build.join("dev")).unwrap();

    let stale = main.join("bin/prw");
    let file = fs::File::create(&stale).unwrap();
    file.set_modified(SystemTime::now() - Duration::from_secs(60))
        .unwrap();

    let installed = home.join(".local/bin/prw");
    fs::write(&installed, "").unwrap();

    let found = Prw::path_in(&home, &build.join("dev"));

    assert_eq!(
        fs::canonicalize(found).unwrap(),
        fs::canonicalize(installed).unwrap()
    );
}
