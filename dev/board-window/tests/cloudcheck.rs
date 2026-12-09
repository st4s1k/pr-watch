use crate::common::{ago, git};
use prw_dev::ship::cloudcheck::{CloudCheck, CloudTip};
use prw_dev::ship::git::Git;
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
