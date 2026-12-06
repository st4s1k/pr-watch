use std::fs;
use std::path::Path;

use mockall::predicate::eq;
use prw_core::git::{Failed, MockGit};
use serde_json::{json, Value};

use super::{label, RefSync};
use crate::refdocs::RefDocs;
use crate::refworld::RefWorld;

#[test]
fn a_fetch_records_the_tip_the_branch_and_the_web_address() {
    let world = RefWorld::new("sync-fetch");
    let folder = world.folder("platform");
    let dir = Path::new(&folder).to_path_buf();
    let mut git = MockGit::new();
    git.expect_prefix().returning(|_| Ok(String::new()));
    git.expect_origin_symrefs()
        .returning(|_| Ok("ref: refs/heads/main\tHEAD\naaa\trefs/heads/main\n".into()));
    git.expect_fetch_ref()
        .with(eq(dir.clone()), eq("main"))
        .times(1)
        .returning(|_, _| Ok(()));
    git.expect_remote_url()
        .returning(|_| Some("git@github.com:acme/platform.git".into()));
    git.expect_resolve()
        .returning(|_, _| "11111112222222".parse().ok());

    let record = RefSync::of(&folder, Some(&git)).sync_one("platform", &Value::Null);
    assert_eq!(record["kind"], json!("git"));
    assert_eq!(record["branch"], json!("main"));
    assert_eq!(record["sha"], json!("11111112222222"));
    assert_eq!(record["web"], json!("https://github.com/acme/platform"));
    assert_eq!(record["error"], Value::Null);
    assert!(!record["fetchedAt"].is_null());
}

#[test]
fn origin_with_no_head_fetches_master_when_it_has_no_main() {
    let world = RefWorld::new("sync-master");
    let folder = world.folder("legacy");
    let dir = Path::new(&folder).to_path_buf();
    let mut git = MockGit::new();
    git.expect_prefix().returning(|_| Ok(String::new()));
    git.expect_origin_symrefs()
        .returning(|_| Ok("bbbbbbb\trefs/heads/master\n".into()));
    git.expect_fetch_ref()
        .with(eq(dir), eq("master"))
        .times(1)
        .returning(|_, _| Ok(()));
    git.expect_remote_url().returning(|_| None);
    git.expect_resolve()
        .returning(|_, _| "bbbbbbb0000000".parse().ok());

    let record = RefSync::of(&folder, Some(&git)).sync_one("legacy", &Value::Null);
    assert_eq!(record["branch"], json!("master"));
    assert_eq!(record["sha"], json!("bbbbbbb0000000"));
    assert_eq!(record["error"], Value::Null);
}

#[test]
fn a_failed_fetch_keeps_the_last_good_commit_and_says_why() {
    let world = RefWorld::new("sync-fail-keep");
    let folder = world.folder("platform");
    let mut git = MockGit::new();
    git.expect_prefix().returning(|_| Ok(String::new()));
    git.expect_origin_symrefs()
        .returning(|_| Err(Failed::Said("host unreachable".into())));
    git.expect_fetch_ref().times(0);

    let before = json!({
        "name": "platform",
        "path": folder,
        "branch": "main",
        "sha": "aaaaaaa1111111",
        "fetchedAt": "2026-12-01T10:00:00Z",
    });
    let record = RefSync::of(&folder, Some(&git)).sync_one("platform", &before);
    assert_eq!(record["sha"], json!("aaaaaaa1111111"));
    assert_eq!(record["branch"], json!("main"));
    assert_eq!(record["error"], json!("fetch failed: host unreachable"));
    assert!(!record["failedAt"].is_null());
}

#[test]
fn a_failed_first_fetch_reads_the_tip_the_folder_has() {
    let world = RefWorld::new("sync-first-fail");
    let folder = world.folder("platform");
    let mut git = MockGit::new();
    git.expect_prefix().returning(|_| Ok(String::new()));
    git.expect_origin_symrefs()
        .returning(|_| Err(Failed::Said("offline".into())));
    git.expect_default_branch().returning(|_| "main".into());
    git.expect_resolve().returning(|_, name| match name {
        "refs/remotes/origin/main" | "refs/remotes/origin/main^{commit}" => {
            "ccccccc1111111".parse().ok()
        }
        _ => None,
    });

    let record = RefSync::of(&folder, Some(&git)).sync_one("platform", &Value::Null);
    assert_eq!(record["branch"], json!("main"));
    assert_eq!(record["sha"], json!("ccccccc1111111"));
    assert_eq!(record["error"], json!("fetch failed: offline"));
}

#[test]
fn a_plain_folder_is_recorded_as_docs_with_its_hash_and_no_branch() {
    let world = RefWorld::new("sync-docs");
    let folder = world.folder("team-notes");
    fs::create_dir_all(world.root.join("team-notes/guides")).unwrap();
    fs::write(
        world.root.join("team-notes/guides/onboarding.md"),
        "start with the queue\n",
    )
    .unwrap();
    let expected = RefDocs::of(&folder).hash().unwrap();

    let record = RefSync::of(&folder, None).sync_one("team-notes", &Value::Null);
    assert_eq!(record["kind"], json!("docs"));
    assert_eq!(record["branch"], Value::Null);
    assert_eq!(record["sha"], json!(expected));
    assert_eq!(record["error"], Value::Null);
}

#[test]
fn the_label_of_a_docs_folder_is_docs_and_its_short_hash() {
    let record = json!({"kind": "docs", "sha": "abcdef1234567890", "branch": null});
    assert_eq!(label(&record).as_deref(), Some("docs abcdef1"));
}
