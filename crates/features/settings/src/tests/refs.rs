use std::fs;

use prw_core::git::{Failed, MockGit};

use super::Kind;
use crate::refworld::RefWorld;

#[test]
fn a_folder_at_the_top_of_a_repo_is_git() {
    let world = RefWorld::new("kind-top");
    let folder = world.folder("platform");
    let mut git = MockGit::new();
    git.expect_prefix().returning(|_| Ok(String::new()));
    assert_eq!(Kind::at(&folder, Some(&git)).unwrap(), Kind::Git);
}

#[test]
fn a_folder_inside_a_repo_is_refused_with_where_it_is() {
    let world = RefWorld::new("kind-inside");
    let folder = world.folder("platform/guides");
    let mut git = MockGit::new();
    git.expect_prefix().returning(|_| Ok("guides/".into()));
    let why = Kind::at(&folder, Some(&git)).unwrap_err().to_string();
    assert_eq!(
        why,
        "not the top of a git repository (it is guides inside one)"
    );
}

#[test]
fn a_plain_folder_is_docs_with_git_or_without() {
    let world = RefWorld::new("kind-docs");
    let folder = world.folder("team-notes");
    let mut git = MockGit::new();
    git.expect_prefix()
        .returning(|_| Err(Failed::Said("not a git repository".into())));
    assert_eq!(Kind::at(&folder, Some(&git)).unwrap(), Kind::Docs);
    assert_eq!(Kind::at(&folder, None).unwrap(), Kind::Docs);
}

#[test]
fn a_folder_with_a_broken_git_is_refused() {
    let world = RefWorld::new("kind-broken");
    let folder = world.folder("broken");
    fs::write(world.root.join("broken/.git"), "not valid").unwrap();
    let mut git = MockGit::new();
    git.expect_prefix()
        .returning(|_| Err(Failed::Said("bad git".into())));
    assert_eq!(
        Kind::at(&folder, Some(&git)).unwrap_err().to_string(),
        "bad git"
    );
}

#[test]
fn a_transient_git_error_on_a_repo_keeps_its_reason() {
    let world = RefWorld::new("kind-transient");
    let folder = world.folder("ops");
    fs::create_dir(world.root.join("ops/.git")).unwrap();
    let mut git = MockGit::new();
    git.expect_prefix()
        .returning(|_| Err(Failed::Said("Resource temporarily unavailable".into())));
    assert_eq!(
        Kind::at(&folder, Some(&git)).unwrap_err().to_string(),
        "Resource temporarily unavailable"
    );

    let mut timed_out = MockGit::new();
    timed_out
        .expect_prefix()
        .returning(|_| Err(Failed::TimedOut));
    assert_eq!(
        Kind::at(&folder, Some(&timed_out)).unwrap_err().to_string(),
        "git took too long"
    );
}

#[test]
fn a_missing_folder_is_not_found() {
    let world = RefWorld::new("kind-missing");
    let missing = world.root.join("missing");
    let missing = missing.to_string_lossy();
    assert_eq!(
        Kind::at(&missing, None).unwrap_err().to_string(),
        "folder not found"
    );
}
