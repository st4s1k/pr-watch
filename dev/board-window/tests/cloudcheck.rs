use crate::common::{ago, git};
use prw_dev::ship::cicheck::CiWorld;
use prw_dev::ship::ciworld::{RealCi, MAX_CHECKED_REFS};
use prw_dev::ship::cloudcheck::{CloudCheck, CloudTip};
use prw_dev::ship::git::CloudChecks;
use prw_dev::ship::world::Real;

fn tip(parent: &str, message: &str) -> Vec<CloudTip> {
    vec![CloudTip {
        parents: parent.to_string(),
        message: message.to_string(),
    }]
}

#[test]
fn a_ready_tip_that_checked_this_tree_is_trusted() {
    let tips = tip("sha1", "End\n\nCHECKED tree1\nREADY\n\n");
    assert!(CloudCheck::trusts(&tips, "sha1", "tree1"));
}

#[test]
fn a_tip_of_another_tree_or_commit_or_with_no_green_check_is_not_trusted() {
    for (parent, message) in [
        ("sha1", "CHECKED tree2\nREADY"),
        ("sha2", "CHECKED tree1\nREADY"),
        ("sha1", "End\n\nREADY"),
        ("sha1", "READY\nCHECKED tree1"),
        ("sha1", "CHECKED tree1\nFAILED red"),
        ("sha1", "CHECKED tree1 not run\nREADY"),
    ] {
        assert!(
            !CloudCheck::trusts(&tip(parent, message), "sha1", "tree1"),
            "{parent} {message}"
        );
    }
}

#[test]
fn the_ship_reads_the_check_from_the_cloud_branch_it_fetched() {
    let base = std::env::temp_dir().join(format!("prw-cloudcheck-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    let dir = base.as_path();
    let run = |args: &[&str]| git(dir, &ago(0), args);
    run(&["init", "-q", "-b", "main"]);
    run(&["commit", "-q", "--allow-empty", "-m", "base"]);
    let before = run(&["rev-parse", "HEAD"]);
    std::fs::write(dir.join("a.txt"), "a").unwrap();
    run(&["add", "a.txt"]);
    run(&["commit", "-q", "-m", "work"]);
    let sha = run(&["rev-parse", "HEAD"]);
    let tree = run(&["rev-parse", "HEAD^{tree}"]);
    let end = format!("Item\n\nCHECKED {tree}\nREADY");
    run(&["commit", "-q", "--allow-empty", "-m", &end]);
    let world = Real::at(&dir.join("dev"), "");
    assert!(!world.cloud_checked(&sha), "no cloud branch yet");
    run(&[
        "update-ref",
        "refs/remotes/origin/cloud/bugs/item-1",
        "HEAD",
    ]);
    assert!(world.cloud_checked(&sha[..7]));
    assert!(!world.cloud_checked(&before));
    std::fs::remove_dir_all(&base).unwrap();
}

#[test]
fn the_ship_trusts_local_ci_checked_ref() {
    let base = std::env::temp_dir().join(format!("prw-ci-checked-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    let dir = base.as_path();
    let run = |args: &[&str]| git(dir, &ago(0), args);
    run(&["init", "-q", "-b", "main"]);
    run(&["commit", "-q", "--allow-empty", "-m", "base"]);
    std::fs::write(dir.join("a.txt"), "a").unwrap();
    run(&["add", "a.txt"]);
    run(&["commit", "-q", "-m", "work"]);
    let sha = run(&["rev-parse", "HEAD"]);
    let tree = run(&["rev-parse", "HEAD^{tree}"]);
    let world = Real::at(&dir.join("dev"), "");
    assert!(!world.cloud_checked(&sha));

    let wrong = run(&[
        "commit-tree",
        &tree,
        "-p",
        &sha,
        "-m",
        "CHECKED wrongtree\nREADY",
    ]);
    run(&[
        "update-ref",
        &format!("refs/ci-checked/{}", &sha[..7]),
        &wrong,
    ]);
    assert!(!world.cloud_checked(&sha));

    let tip = run(&[
        "commit-tree",
        &tree,
        "-p",
        &sha,
        "-m",
        &format!("CHECKED {tree}\nREADY"),
    ]);
    run(&[
        "update-ref",
        &format!("refs/ci-checked/{}", &sha[..7]),
        &tip,
    ]);
    assert!(world.cloud_checked(&sha[..7]));
    std::fs::remove_dir_all(&base).unwrap();
}

#[test]
fn cloud_checked_reads_for_each_ref_records_in_one_parse() {
    let raw = "\nsha0\x00first\n\nCHECKED tree0\nREADY\n\x1e\nsha1\x00second\n\nCHECKED tree1\nREADY\n\x1e\n";
    let tips = CloudCheck::tips_from_refs(raw);
    assert_eq!(tips.len(), 2);
    assert!(CloudCheck::trusts(&tips, "sha0", "tree0"));
    assert!(CloudCheck::trusts(&tips, "sha1", "tree1"));
    assert!(!CloudCheck::trusts(&tips, "sha1", "tree0"));
}

#[test]
fn record_checked_prunes_old_ci_checked_refs() {
    let base = std::env::temp_dir().join(format!("prw-ci-prune-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    let dir = base.as_path();
    let run = |args: &[&str]| git(dir, &ago(0), args);
    run(&["init", "-q", "-b", "main"]);
    let mut last_sha = String::new();
    let mut last_tree = String::new();
    for i in 0..=(MAX_CHECKED_REFS + 3) {
        std::fs::write(dir.join("a.txt"), format!("{i}\n")).unwrap();
        run(&["add", "a.txt"]);
        run(&["commit", "-q", "-m", &format!("c{i}")]);
        last_sha = run(&["rev-parse", "HEAD"]);
        last_tree = run(&["rev-parse", "HEAD^{tree}"]);
        let tip = run(&[
            "commit-tree",
            &last_tree,
            "-p",
            &last_sha,
            "-m",
            &format!("CHECKED {last_tree}\nREADY"),
        ]);
        run(&[
            "update-ref",
            &format!("refs/ci-checked/{}", &last_sha[..7]),
            &tip,
        ]);
    }
    let world = Real::at(&dir.join("dev"), "");
    assert!(RealCi::from(&world, &last_sha).record_checked(&last_sha, &last_tree));
    let refs = run(&["for-each-ref", "--format=%(refname)", "refs/ci-checked/"]);
    let count = refs.lines().filter(|l| !l.is_empty()).count();
    assert!(
        count <= MAX_CHECKED_REFS,
        "expected <= {MAX_CHECKED_REFS} refs, got {count}"
    );
    assert!(refs
        .lines()
        .any(|r| r == format!("refs/ci-checked/{}", &last_sha[..7])));
    assert!(world.cloud_checked(&last_sha));
    std::fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_refused_push_says_what_git_said() {
    let base = std::env::temp_dir().join(format!("prw-ci-push-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let dir = base.join("repo");
    std::fs::create_dir_all(&dir).unwrap();
    let run = |args: &[&str]| git(&dir, &ago(0), args);
    run(&["init", "-q", "-b", "main"]);
    run(&["commit", "-q", "--allow-empty", "-m", "base"]);
    let world = Real::at(&dir.join("dev"), "");
    let push = || {
        let sha = run(&["rev-parse", "HEAD"]);
        RealCi::from(&world, &sha).push_ref(&sha, "ci/check/ship")
    };
    let why = push().unwrap_err().to_string();
    assert!(why.starts_with("fatal: "), "{why}");

    let origin = base.join("origin.git");
    let at = origin.display().to_string();
    run(&["init", "-q", "--bare", "-b", "main", &at]);
    run(&["remote", "add", "origin", &at]);
    push().unwrap();
    std::fs::write(origin.join("refs/heads/ci/check/ship.lock"), "").unwrap();
    run(&["commit", "-q", "--allow-empty", "-m", "next"]);
    let why = push().unwrap_err().to_string();
    assert!(why.starts_with("! [remote rejected] "), "{why}");
    assert!(!why.contains('\n'), "{why}");
    std::fs::remove_dir_all(&base).unwrap();
}
