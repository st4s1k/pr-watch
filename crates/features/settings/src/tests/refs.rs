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

#[test]
fn two_confluence_pages_with_the_same_title_get_two_names() {
    let world = RefWorld::new("names-same-title");
    let first = "https://acme.atlassian.net/wiki/spaces/ENG/pages/111/Architecture";
    let second = "https://acme.atlassian.net/wiki/spaces/OPS/pages/222/Architecture";
    world.configure(&[first, second]);
    world.save_refs(&serde_json::json!({
        first: {"kind": "confluence", "title": "Architecture", "sha": "3"},
        second: {"kind": "confluence", "title": "Architecture", "sha": "9"},
    }));

    let repos = super::RefRepos::of(&world.state_dir);
    let names: Vec<String> = repos.folders().into_iter().map(|(_, name)| name).collect();
    assert_ne!(
        names[0], names[1],
        "each page needs a name of its own: {names:?}"
    );
    assert_eq!(repos.find(&names[1]).unwrap().0, second);
}

#[test]
fn clashing_page_names_stay_the_same_when_the_sha_changes() {
    let world = RefWorld::new("names-stable");
    let first = "https://acme.atlassian.net/wiki/spaces/ENG/pages/111/Architecture";
    let second = "https://acme.atlassian.net/wiki/spaces/OPS/pages/222/Architecture";
    world.configure(&[first, second]);
    let names = |sha: &str| {
        world.save_refs(&serde_json::json!({
            first: {"kind": "confluence", "title": "Architecture", "sha": sha},
            second: {"kind": "confluence", "title": "Architecture", "sha": "9"},
        }));
        let repos = super::RefRepos::of(&world.state_dir);
        repos
            .folders()
            .into_iter()
            .map(|(_, name)| name)
            .collect::<Vec<_>>()
    };
    let before = names("3");
    assert_eq!(before, vec!["Architecture (ENG)", "Architecture (OPS)"]);
    assert_eq!(names("4"), before);
}

#[test]
fn a_page_with_a_unique_title_keeps_its_plain_title() {
    let world = RefWorld::new("names-unique");
    let first = "https://acme.atlassian.net/wiki/spaces/ENG/pages/111/Architecture";
    let second = "https://acme.atlassian.net/wiki/spaces/OPS/pages/222/Runbook";
    world.configure(&[first, second]);
    world.save_refs(&serde_json::json!({
        first: {"kind": "confluence", "title": "Architecture", "sha": "3"},
        second: {"kind": "confluence", "title": "Runbook", "sha": "9"},
    }));
    let repos = super::RefRepos::of(&world.state_dir);
    let names: Vec<String> = repos.folders().into_iter().map(|(_, name)| name).collect();
    assert_eq!(names, vec!["Architecture", "Runbook"]);
}

#[test]
fn pages_in_one_space_with_one_title_get_their_ids() {
    let world = RefWorld::new("names-ids");
    let first = "https://acme.atlassian.net/wiki/spaces/ENG/pages/111/Architecture";
    let second = "https://acme.atlassian.net/wiki/spaces/ENG/pages/222/Architecture";
    world.configure(&[first, second]);
    world.save_refs(&serde_json::json!({
        first: {"kind": "confluence", "title": "Architecture", "sha": "3"},
        second: {"kind": "confluence", "title": "Architecture", "sha": "9"},
    }));
    let repos = super::RefRepos::of(&world.state_dir);
    let names: Vec<String> = repos.folders().into_iter().map(|(_, name)| name).collect();
    assert_eq!(
        names,
        vec!["Architecture (ENG/111)", "Architecture (ENG/222)"]
    );
}
