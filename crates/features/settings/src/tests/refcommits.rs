use std::fs;

use prw_core::git::{Failed, MockGit};
use prw_store::store;
use serde_json::{json, Value};

use super::RefCommits;
use crate::refdocs::RefDocs;
use crate::refs::RefRepos;
use crate::refworld::RefWorld;
use crate::Error;

fn failing_git(message: &'static str) -> MockGit {
    let mut git = MockGit::new();
    git.expect_prefix().returning(|_| Ok(String::new()));
    git.expect_origin_symrefs()
        .returning(move |_| Err(Failed::Said(message.into())));
    git.expect_default_branch().returning(|_| "main".into());
    git.expect_resolve().returning(|_, _| None);
    git
}

fn good_git() -> MockGit {
    let mut git = MockGit::new();
    git.expect_prefix().returning(|_| Ok(String::new()));
    git.expect_origin_symrefs()
        .returning(|_| Ok("ref: refs/heads/main\tHEAD\n".into()));
    git.expect_fetch_ref().times(1).returning(|_, _| Ok(()));
    git.expect_remote_url().returning(|_| None);
    git.expect_resolve()
        .returning(|_, _| "11111112222222".parse().ok());
    git
}

fn unused_git() -> MockGit {
    MockGit::new()
}

#[test]
fn a_failed_sync_opens_one_error_and_the_next_good_sync_closes_it() {
    let world = RefWorld::new("commits-err");
    let folder = world.folder("platform");
    world.configure(&[&folder]);

    let failing = failing_git("network down");
    let failed = RefCommits::of(&world.state_dir, Some(&failing))
        .sync()
        .unwrap();
    assert_eq!(failed[0]["error"], json!("fetch failed: network down"));

    let conn = store::open(&world.state_dir.db()).unwrap();
    let open = prw_errors::Record::list(&conn, false).unwrap();
    assert_eq!(open.len(), 1);
    assert_eq!(open[0].source, "reference repos:platform");

    let good = good_git();
    let ok = RefCommits::of(&world.state_dir, Some(&good))
        .sync()
        .unwrap();
    assert!(ok[0]["error"].is_null());

    let after = prw_errors::Record::list(&conn, false).unwrap();
    assert!(after.is_empty(), "{after:?}");
}

fn world_with_an_open_fetch_warning(name: &str) -> RefWorld {
    let world = RefWorld::new(name);
    let folder = world.folder("platform");
    world.configure(&[&folder]);
    let failing = failing_git("network down");
    RefCommits::of(&world.state_dir, Some(&failing))
        .sync()
        .unwrap();
    assert_eq!(open_warnings(&world), ["reference repos:platform"]);
    world
}

fn open_warnings(world: &RefWorld) -> Vec<String> {
    let conn = store::open(&world.state_dir.db()).unwrap();
    prw_errors::Record::list(&conn, false)
        .unwrap()
        .into_iter()
        .map(|record| record.source)
        .collect()
}

#[test]
fn a_sync_while_config_json_does_not_read_fetches_nothing_and_keeps_the_open_warning() {
    let world = world_with_an_open_fetch_warning("commits-broken-sync");
    let refs_before = fs::read_to_string(world.state_dir.join("refs.json")).unwrap();
    world.break_config();

    let why = RefCommits::of(&world.state_dir, Some(&unused_git()))
        .sync()
        .unwrap_err();

    assert!(matches!(why, Error::Config(_)), "{why}");
    assert_eq!(open_warnings(&world), ["reference repos:platform"]);
    assert_eq!(
        fs::read_to_string(world.state_dir.join("refs.json")).unwrap(),
        refs_before
    );
}

#[test]
fn fetch_now_while_config_json_does_not_read_fails_with_the_files_fault() {
    let world = world_with_an_open_fetch_warning("commits-broken-fetch-now");
    world.break_config();

    let answer = RefCommits::of(&world.state_dir, Some(&unused_git())).fetch_now();

    assert_eq!(answer["ok"], json!(false));
    let message = answer["message"].as_str().unwrap();
    assert!(
        message.starts_with("config.json does not parse: line 1"),
        "{message}"
    );
    assert_eq!(open_warnings(&world), ["reference repos:platform"]);
}

#[test]
fn a_sync_after_the_repo_is_removed_from_a_good_file_closes_its_warning() {
    let world = world_with_an_open_fetch_warning("commits-removed");
    world.configure(&[]);

    RefCommits::of(&world.state_dir, Some(&unused_git()))
        .sync()
        .unwrap();

    assert_eq!(open_warnings(&world), Vec::<String>::new());
}

#[test]
fn no_config_json_is_no_fault_and_nothing_to_fetch() {
    let world = RefWorld::new("commits-no-config");

    let answer = RefCommits::of(&world.state_dir, Some(&unused_git())).fetch_now();

    assert_eq!(answer["ok"], json!(true));
    assert_eq!(answer["message"], json!("fetched 0 reference repos"));
    assert_eq!(answer["repos"], json!([]));
}

#[test]
fn finding_a_repo_while_config_json_does_not_read_says_the_files_fault() {
    let world = RefWorld::new("commits-broken-find");
    let folder = world.folder("platform");
    world.configure(&[&folder]);
    world.break_config();

    let why = RefRepos::of(&world.state_dir)
        .find("platform")
        .unwrap_err()
        .to_string();

    assert!(
        why.starts_with("config.json does not parse: line 1"),
        "{why}"
    );
}

#[test]
fn a_file_that_broke_after_a_good_read_still_shows_the_repos_it_had() {
    let world = RefWorld::new("commits-broken-shown");
    let folder = world.folder("platform");
    world.configure(&[&folder]);
    let repos = RefRepos::of(&world.state_dir);
    assert_eq!(repos.folders(), [(folder.clone(), "platform".to_string())]);
    world.break_config();

    assert_eq!(repos.folders(), [(folder, "platform".to_string())]);
}

#[test]
fn the_read_commit_is_the_recorded_one_while_the_folder_has_it() {
    let world = RefWorld::new("commits-kept");
    let folder = world.folder("platform");
    world.configure(&[&folder]);
    world.save_refs(&json!({
        &folder: {"name": "platform", "path": &folder, "branch": "main", "sha": "aaaaaaa1111111"}
    }));

    let mut git = MockGit::new();
    git.expect_prefix().returning(|_| Ok(String::new()));
    git.expect_has_commit()
        .returning(|_, sha| sha.as_str() == "aaaaaaa1111111");

    let (record, sha) = RefCommits::of(&world.state_dir, Some(&git))
        .commit_read(&folder, "platform")
        .unwrap();
    assert_eq!(sha, "aaaaaaa1111111");
    assert_eq!(record["kind"], json!("git"));
}

#[test]
fn a_recorded_commit_that_is_gone_reads_the_tip_of_the_default_branch() {
    let world = RefWorld::new("commits-gone");
    let folder = world.folder("platform");
    world.configure(&[&folder]);
    world.save_refs(&json!({
        &folder: {"name": "platform", "path": &folder, "branch": "main", "sha": "01ddead"}
    }));

    let mut git = MockGit::new();
    git.expect_prefix().returning(|_| Ok(String::new()));
    git.expect_has_commit().returning(|_, _| false);
    git.expect_default_branch().returning(|_| "main".into());
    git.expect_resolve().returning(|_, name| match name {
        "refs/remotes/origin/main" | "refs/remotes/origin/main^{commit}" => {
            "aaabbb1234567".parse().ok()
        }
        _ => None,
    });

    let (record, sha) = RefCommits::of(&world.state_dir, Some(&git))
        .commit_read(&folder, "platform")
        .unwrap();
    assert_eq!(sha, "aaabbb1234567");
    assert_eq!(record["branch"], json!("main"));
}

#[test]
fn nothing_fetched_and_no_origin_branch_is_refused_with_the_sync_word() {
    let world = RefWorld::new("commits-unfetched");
    let folder = world.folder("platform");
    world.configure(&[&folder]);

    let mut git = MockGit::new();
    git.expect_prefix().returning(|_| Ok(String::new()));
    git.expect_default_branch().returning(|_| "main".into());
    git.expect_resolve().returning(|_, _| None);

    let why = RefCommits::of(&world.state_dir, Some(&git))
        .commit_read(&folder, "platform")
        .unwrap_err()
        .to_string();
    assert!(why.contains("ticket-workflow read refs sync"), "{why}");
}

#[test]
fn changed_names_only_the_read_paths_that_differ() {
    let world = RefWorld::new("commits-changed");
    let folder = world.folder("platform");
    world.configure(&[&folder]);
    world.save_refs(&json!({
        &folder: {"name": "platform", "path": &folder, "kind": "git", "sha": "22222222222222"}
    }));

    let git = git_whose_diff(|| Ok(vec!["a.md".into(), "other.md".into()]));

    let found = RefCommits::of(&world.state_dir, Some(&git)).changed(
        "platform",
        "11111111111111",
        &["a.md".into(), "b.md".into()],
    );
    assert_eq!(found, vec!["a.md".to_string()]);
}

fn git_whose_diff(diff: fn() -> Result<Vec<String>, Failed>) -> MockGit {
    let mut git = MockGit::new();
    git.expect_has_commit().returning(|_, _| true);
    git.expect_changed().returning(move |_, _, _| diff());
    git
}

#[test]
fn a_since_commit_that_is_gone_counts_every_read_path() {
    let world = RefWorld::new("commits-since-gone");
    let folder = world.folder("platform");
    world.configure(&[&folder]);
    world.save_refs(&json!({
        &folder: {"name": "platform", "path": &folder, "kind": "git", "sha": "22222222222222"}
    }));

    let mut git = MockGit::new();
    git.expect_has_commit().returning(|_, _| false);

    let found = RefCommits::of(&world.state_dir, Some(&git)).changed(
        "platform",
        "33333333333333",
        &["a.md".into(), "b.md".into()],
    );
    assert_eq!(found, vec!["a.md".to_string(), "b.md".to_string()]);
}

#[test]
fn a_diff_that_fails_counts_every_read_path() {
    let world = RefWorld::new("commits-diff-fails");
    let folder = world.folder("platform");
    world.configure(&[&folder]);
    world.save_refs(&json!({
        &folder: {"name": "platform", "path": &folder, "kind": "git", "sha": "22222222222222"}
    }));

    let git = git_whose_diff(|| Err(Failed::Said("timeout".into())));

    let found = RefCommits::of(&world.state_dir, Some(&git)).changed(
        "platform",
        "11111111111111",
        &["a.md".into(), "b.md".into()],
    );
    assert_eq!(found, vec!["a.md".to_string(), "b.md".to_string()]);
}

#[test]
fn a_docs_folder_compares_each_files_hash() {
    let world = RefWorld::new("commits-docs");
    let folder = world.folder("notes");
    fs::write(world.root.join("notes/same.md"), "unchanged\n").unwrap();
    fs::write(world.root.join("notes/edited.md"), "changed\n").unwrap();
    let since = RefDocs::of(&folder).file_hash("same.md");
    world.configure(&[&folder]);
    world.save_refs(&json!({
        &folder: {"name": "notes", "path": &folder, "kind": "docs", "sha": "folderhash"}
    }));

    let found = RefCommits::of(&world.state_dir, None).changed(
        "notes",
        &since,
        &["same.md".into(), "edited.md".into()],
    );
    assert_eq!(found, vec!["edited.md".to_string()]);
}

#[test]
fn fetch_now_says_how_many_it_fetched_or_each_failure() {
    let world = RefWorld::new("commits-fetch-now");
    let folder = world.folder("platform");
    world.configure(&[&folder]);

    let good = good_git();
    let ok = RefCommits::of(&world.state_dir, Some(&good)).fetch_now();
    assert_eq!(ok["ok"], json!(true));
    assert_eq!(ok["message"], json!("fetched 1 reference repo"));

    let bad = failing_git("denied");
    let failed = RefCommits::of(&world.state_dir, Some(&bad)).fetch_now();
    assert_eq!(failed["ok"], json!(false));
    assert_eq!(failed["message"], json!("platform: fetch failed: denied"));
}

#[test]
fn sync_skips_fetch_when_origin_tip_already_matches_local_tip() {
    let world = RefWorld::new("commits-skip-fetch");
    let folder = world.folder("platform");
    world.configure(&[&folder]);

    let mut git = MockGit::new();
    git.expect_prefix().returning(|_| Ok(String::new()));
    git.expect_origin_symrefs().returning(|_| {
        Ok(
            "ref: refs/heads/main\tHEAD\n11111112222222\tHEAD\n11111112222222\trefs/heads/main\n"
                .into(),
        )
    });
    git.expect_fetch_ref().times(0);
    git.expect_remote_url().returning(|_| None);
    git.expect_resolve()
        .returning(|_, _| "11111112222222".parse().ok());

    let records = RefCommits::of(&world.state_dir, Some(&git)).sync().unwrap();
    assert!(records[0]["error"].is_null());
    assert_eq!(records[0]["sha"], json!("11111112222222"));
}

#[test]
fn sync_fetches_reference_repos_in_parallel() {
    use std::sync::{Arc, Condvar, Mutex};
    use std::time::Duration;

    let world = RefWorld::new("commits-parallel");
    let first = world.folder("first");
    let second = world.folder("second");
    world.configure(&[&first, &second]);

    let gate = Arc::new((Mutex::new(0usize), Condvar::new()));
    let gate_in = Arc::clone(&gate);

    let mut git = MockGit::new();
    git.expect_prefix().returning(|_| Ok(String::new()));
    git.expect_origin_symrefs().returning(move |_| {
        let (lock, ready) = &*gate_in;
        let mut arrived = lock.lock().unwrap();
        *arrived += 1;
        ready.notify_all();
        let (arrived, _) = ready
            .wait_timeout_while(arrived, Duration::from_millis(200), |count| *count < 2)
            .unwrap();
        if *arrived < 2 {
            return Err(Failed::Said("sync ran sequentially".into()));
        }
        Ok("ref: refs/heads/main\tHEAD\n11111112222222\trefs/heads/main\n".into())
    });
    git.expect_remote_url().returning(|_| None);
    git.expect_resolve()
        .returning(|_, _| "11111112222222".parse().ok());

    let records = RefCommits::of(&world.state_dir, Some(&git)).sync().unwrap();
    assert_eq!(records.len(), 2);
    assert!(records[0]["error"].is_null(), "{:?}", records[0]["error"]);
    assert!(records[1]["error"].is_null(), "{:?}", records[1]["error"]);
}

#[test]
fn a_quiet_ref_sync_runs_no_git_and_moves_only_its_fetched_time() {
    use std::collections::HashMap;
    use std::path::Path;

    let world = RefWorld::new("commits-quiet-known-tip");
    let folder = world.folder("platform");
    fs::create_dir_all(Path::new(&folder).join(".git")).unwrap();
    world.configure(&[&folder]);
    world.save_refs(&json!({
        &folder: {
            "name": "platform",
            "path": &folder,
            "kind": "git",
            "branch": "main",
            "sha": "11111112222222",
            "web": "https://github.com/acme/platform",
            "remoteUrl": "git@github.com:acme/platform.git",
            "fetchedAt": "2026-12-19T10:00:00Z",
            "error": null,
            "failedAt": null
        }
    }));
    let refs_file = world.state_dir.join("refs.json");
    let mut expected: Value =
        serde_json::from_str(&fs::read_to_string(&refs_file).unwrap()).unwrap();
    assert!(!world.state_dir.db().exists());

    let git = MockGit::default();
    let tips = HashMap::from([(
        "https://github.com/acme/platform".to_string(),
        "11111112222222".to_string(),
    )]);

    let records = RefCommits::of(&world.state_dir, Some(&git))
        .with_known_tips(&tips)
        .sync()
        .unwrap();
    assert_eq!(records.len(), 1);
    assert_eq!(records[0]["sha"], json!("11111112222222"));
    assert!(records[0]["error"].is_null());
    let kept: Value = serde_json::from_str(&fs::read_to_string(&refs_file).unwrap()).unwrap();
    let fetched_at = kept[&folder]["fetchedAt"].as_str().unwrap();
    assert!(fetched_at > "2026-12-19T10:00:00Z", "{fetched_at}");
    expected[&folder]["fetchedAt"] = json!(fetched_at);
    assert_eq!(kept, expected);
    assert!(!world.state_dir.db().exists());
}

#[test]
fn ref_sync_skips_ls_remote_and_keeps_record_when_watched_repo_is_unread() {
    use std::collections::HashSet;
    use std::path::Path;

    let world = RefWorld::new("commits-unread-watched");
    let folder = world.folder("platform");
    fs::create_dir_all(Path::new(&folder).join(".git")).unwrap();
    world.configure(&[&folder]);
    world.save_refs(&json!({
        &folder: {
            "name": "platform",
            "path": &folder,
            "kind": "git",
            "branch": "main",
            "sha": "11111112222222",
            "web": "https://github.com/acme/platform",
            "remoteUrl": "git@github.com:acme/platform.git",
            "fetchedAt": "2026-12-19T10:00:00Z",
            "error": null,
            "failedAt": null
        }
    }));

    let refs_file = world.state_dir.join("refs.json");
    let before = fs::read_to_string(&refs_file).unwrap();

    let mut git = MockGit::default();
    git.expect_origin_symrefs().times(0);
    let unread = HashSet::from(["https://github.com/acme/platform".to_string()]);

    let records = RefCommits::of(&world.state_dir, Some(&git))
        .with_unread_urls(&unread)
        .sync()
        .unwrap();
    assert_eq!(records.len(), 1);
    assert_eq!(records[0]["sha"], json!("11111112222222"));
    assert_eq!(records[0]["fetchedAt"], json!("2026-12-19T10:00:00Z"));
    assert!(records[0]["error"].is_null());
    assert_eq!(fs::read_to_string(&refs_file).unwrap(), before);
}
