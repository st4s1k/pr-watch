use std::fs;
use std::path::Path;

use mockall::predicate::eq;
use prw_core::git::{Failed, MockGit};
use serde_json::{json, Value};

use super::{label, line, RefSync};
use crate::refdocs::RefDocs;
use crate::refworld::RefWorld;
use prw_types::clock;

fn repo_git() -> MockGit {
    let mut git = MockGit::new();
    git.expect_prefix().returning(|_| Ok(String::new()));
    git
}

#[test]
fn a_fetch_records_the_tip_the_branch_and_the_web_address() {
    let world = RefWorld::new("sync-fetch");
    let folder = world.folder("platform");
    let dir = Path::new(&folder).to_path_buf();
    let mut git = repo_git();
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
    let mut git = repo_git();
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
    let mut git = repo_git();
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
    let mut git = repo_git();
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

#[test]
fn known_tip_skips_ls_remote_and_fetch_when_local_matches() {
    use std::collections::HashMap;

    let world = RefWorld::new("sync-known-tip");
    let folder = world.folder("platform");
    let dir = Path::new(&folder).to_path_buf();

    let mut tips = HashMap::new();
    tips.insert(
        "https://github.com/acme/platform".to_string(),
        "11111112222222".to_string(),
    );

    let mut matching = repo_git();
    matching
        .expect_remote_url()
        .returning(|_| Some("git@github.com:acme/platform.git".into()));
    matching
        .expect_default_branch()
        .returning(|_| "main".into());
    matching.expect_resolve().returning(|_, name| match name {
        "refs/remotes/origin/main" | "refs/remotes/origin/main^{commit}" => {
            "11111112222222".parse().ok()
        }
        _ => None,
    });
    matching.expect_origin_symrefs().times(0);
    matching.expect_fetch_ref().times(0);

    let record = RefSync::of(&folder, Some(&matching))
        .with_known_tips(&tips)
        .sync_one("platform", &Value::Null);
    assert_eq!(record["sha"], json!("11111112222222"));
    assert_eq!(record["branch"], json!("main"));
    assert_eq!(record["error"], Value::Null);

    let mut moved = repo_git();
    moved
        .expect_remote_url()
        .returning(|_| Some("git@github.com:acme/platform.git".into()));
    moved.expect_default_branch().returning(|_| "main".into());
    let fetched = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let fetched_check = std::sync::Arc::clone(&fetched);
    moved
        .expect_fetch_ref()
        .with(eq(dir), eq("main"))
        .times(1)
        .returning(move |_, _| {
            fetched_check.store(true, std::sync::atomic::Ordering::SeqCst);
            Ok(())
        });
    let fetched_read = std::sync::Arc::clone(&fetched);
    moved.expect_resolve().returning(move |_, name| match name {
        "refs/remotes/origin/main" => "11111112222222".parse().ok(),
        "refs/remotes/origin/main^{commit}" => {
            if fetched_read.load(std::sync::atomic::Ordering::SeqCst) {
                "22222223333333".parse().ok()
            } else {
                "11111112222222".parse().ok()
            }
        }
        _ => None,
    });
    moved.expect_origin_symrefs().times(0);

    let mut moved_tips = HashMap::new();
    moved_tips.insert(
        "https://github.com/acme/platform".to_string(),
        "22222223333333".to_string(),
    );
    let moved_record = RefSync::of(&folder, Some(&moved))
        .with_known_tips(&moved_tips)
        .sync_one("platform", &Value::Null);
    assert_eq!(moved_record["sha"], json!("22222223333333"));

    let mut unwatched = repo_git();
    unwatched
        .expect_remote_url()
        .returning(|_| Some("git@github.com:acme/other.git".into()));
    unwatched
        .expect_origin_symrefs()
        .times(1)
        .returning(|_| Ok("ref: refs/heads/main\tHEAD\n33333334444444\trefs/heads/main\n".into()));
    unwatched.expect_fetch_ref().times(0);
    unwatched
        .expect_resolve()
        .returning(|_, _| "33333334444444".parse().ok());
    let unwatched_record = RefSync::of(&folder, Some(&unwatched))
        .with_known_tips(&tips)
        .sync_one("other", &Value::Null);
    assert_eq!(unwatched_record["sha"], json!("33333334444444"));
}

#[test]
fn known_tip_falls_through_to_origin_symrefs_when_local_branch_missing() {
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;

    let world = RefWorld::new("sync-known-tip-fallback");
    let folder = world.folder("platform");
    let dir = Path::new(&folder).to_path_buf();

    let mut tips = HashMap::new();
    tips.insert(
        "https://github.com/acme/platform".to_string(),
        "44444445555555".to_string(),
    );

    let fetched = Arc::new(AtomicBool::new(false));
    let fetched_set = Arc::clone(&fetched);
    let fetched_read = Arc::clone(&fetched);

    let mut git = repo_git();
    git.expect_remote_url()
        .returning(|_| Some("git@github.com:acme/platform.git".into()));
    git.expect_default_branch().returning(|_| "main".into());
    git.expect_origin_symrefs()
        .times(1)
        .returning(|_| Ok("ref: refs/heads/main\tHEAD\n44444445555555\trefs/heads/main\n".into()));
    git.expect_fetch_ref()
        .with(eq(dir), eq("main"))
        .times(1)
        .returning(move |_, _| {
            fetched_set.store(true, Ordering::SeqCst);
            Ok(())
        });
    git.expect_resolve().returning(move |_, name| {
        if fetched_read.load(Ordering::SeqCst) && name == "refs/remotes/origin/main^{commit}" {
            "44444445555555".parse().ok()
        } else {
            None
        }
    });

    let record = RefSync::of(&folder, Some(&git))
        .with_known_tips(&tips)
        .sync_one("platform", &Value::Null);
    assert_eq!(record["sha"], json!("44444445555555"));
    assert_eq!(record["branch"], json!("main"));
    assert_eq!(record["error"], Value::Null);
}

#[test]
fn a_watched_repo_whose_default_branch_was_renamed_follows_the_new_one() {
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;

    let world = RefWorld::new("sync-known-tip-renamed");
    let folder = world.folder("platform");
    let mut tips = HashMap::new();
    tips.insert(
        "https://github.com/acme/platform".to_string(),
        "66666667777777".to_string(),
    );
    let fetched_main = Arc::new(AtomicBool::new(false));
    let (set, read) = (Arc::clone(&fetched_main), Arc::clone(&fetched_main));

    let mut git = repo_git();
    git.expect_remote_url()
        .returning(|_| Some("git@github.com:acme/platform.git".into()));
    git.expect_default_branch().returning(|_| "master".into());
    git.expect_origin_symrefs()
        .returning(|_| Ok("ref: refs/heads/main\tHEAD\n66666667777777\trefs/heads/main\n".into()));
    git.expect_fetch_ref().returning(move |_, branch| {
        if branch == "main" {
            set.store(true, Ordering::SeqCst);
            Ok(())
        } else {
            Err(Failed::Said(format!(
                "fatal: couldn't find remote ref {branch}"
            )))
        }
    });
    git.expect_resolve().returning(move |_, name| match name {
        "refs/remotes/origin/master" | "refs/remotes/origin/master^{commit}" => {
            "55555556666666".parse().ok()
        }
        "refs/remotes/origin/main" | "refs/remotes/origin/main^{commit}"
            if read.load(Ordering::SeqCst) =>
        {
            "66666667777777".parse().ok()
        }
        _ => None,
    });

    let record = RefSync::of(&folder, Some(&git))
        .with_known_tips(&tips)
        .sync_one("platform", &Value::Null);
    assert_eq!(
        (&record["branch"], &record["sha"], &record["error"]),
        (&json!("main"), &json!("66666667777777"), &Value::Null)
    );
}

#[test]
fn the_line_of_a_repo_says_how_long_ago_it_was_fetched() {
    let fetched = 1_797_500_000;
    let record = json!({"kind": "docs", "sha": "1111111222", "fetchedAt": clock::stamp(fetched)});
    for (secs, words) in [
        (5, "just now"),
        (42, "42 s ago"),
        (26 * 60, "26 min ago"),
        (3 * clock::DAY, "3 d ago"),
        (9 * clock::DAY, "1 w ago"),
    ] {
        let shown = line(&record, fetched + secs);
        assert!(shown.starts_with(&format!("fetched {words} · ")), "{shown}");
    }
}
