use std::fs;

use prw_core::jira::confluence::ConfluencePage;
use prw_core::jira::Fail;
use prw_core::ticketboard::signedout::SignedOut;
use prw_core::ticketboard::MockTicketBoard;
use prw_pr::engine::PrivateHead;
use prw_pr::picture::Picture;
use prw_settings::refcommits::RefCommits;
use prw_settings::refconfluence::PAGE_FILE;
use prw_settings::refs::{Kind, RefRepos};
use prw_store::keep;
use serde_json::json;

use super::*;
use crate::lockqa::Source;
use crate::sessionworld::{World, KEY};

const SITE: &str = "https://acme.atlassian.net";
const URL: &str = "https://acme.atlassian.net/wiki/spaces/ENG/pages/123456/Architecture+Decisions";

fn board_at(version: u64) -> MockTicketBoard {
    let mut board = MockTicketBoard::new();
    board.expect_site().returning(|| SITE.into());
    board.expect_confluence_page().returning(move |_| {
        Ok(ConfluencePage {
            id: "123456".into(),
            title: "Architecture decisions".into(),
            version,
            updated: "2026-11-03".into(),
            text: format!("Version {version} rules.\n"),
        })
    });
    board
}

#[test]
fn a_newer_confluence_page_version_marks_the_review_out_of_date_by_title() {
    let mut world = World::new("refschange-confluence");
    let config = json!({
        "me": "me",
        "jira_site": SITE,
        "reference_repos": [URL],
    });
    let state_dir = world.state_dir();
    fs::write(state_dir.config(), config.to_string()).unwrap();

    let v12 = board_at(12);
    RefCommits::of(&state_dir, None)
        .with_board(Ok(&v12))
        .sync()
        .unwrap();

    world.picture(&Picture {
        key: KEY.into(),
        head: "abc1230".parse().ok(),
        ..Picture::default()
    });
    world.ctx(|_, _, _, ctx| {
        PrivateHead::set(ctx.conn, KEY, "abc1230").unwrap();
        keep::Keep::on(ctx.conn)
            .note_put(
                READ,
                KEY,
                &json!({
                    "head": "abc1230",
                    "reads": {"Architecture decisions": {PAGE_FILE: "12"}}
                })
                .to_string(),
            )
            .unwrap();
        RefsChange::watch(ctx, &state_dir, None, Ok(&v12)).unwrap();
    });
    assert_eq!(RefsChange::marked(&world.conn, KEY).unwrap(), None);

    let v13 = board_at(13);
    world.ctx(|_, _, _, ctx| {
        RefsChange::watch(ctx, &state_dir, None, Ok(&v13)).unwrap();
    });
    assert_eq!(
        RefsChange::marked(&world.conn, KEY).unwrap().as_deref(),
        Some("Architecture decisions changed")
    );

    let keychain = "the keychain did not give the Jira login: the keychain is locked";
    let unread = SignedOut::Unread(Fail::Failed {
        status: None,
        line: keychain.into(),
    });
    world.ctx(|_, _, _, ctx| {
        RefsChange::watch(ctx, &state_dir, None, Err(unread)).unwrap();
    });
    assert_eq!(
        RefRepos::of(&state_dir).status()[0]["error"],
        json!(keychain)
    );
    assert_eq!(PrivateHead::get(&world.conn, KEY).unwrap(), None);
}

fn read_note(world: &World, reads: &serde_json::Value) {
    keep::Keep::on(&world.conn)
        .note_put(
            READ,
            KEY,
            &json!({"head": "abc1230", "reads": reads}).to_string(),
        )
        .unwrap();
}

#[test]
fn a_repo_read_outside_the_reference_repos_is_listed_with_its_commit_and_a_link() {
    let world = World::new("refschange-read-repos");
    read_note(
        &world,
        &json!({
            "acme/money-lib": {"src/lib.rs": "aaaa1111", ".": "aaaa1111"},
            "ghe.test/acme/billing": {"a.rs": "bbbb2222"},
            "Docs CI/CD": {"page": "7"},
            "architecture": {"a.md": "cccc3333"},
        }),
    );
    let known = vec![Source {
        name: "Docs CI/CD".into(),
        kind: Kind::Confluence,
        sha: "7".into(),
        date: None,
        error: None,
        web: None,
        used: false,
    }];

    let listed: Vec<(String, String, Option<String>, bool)> =
        Source::read_by(&world.conn, KEY, "s1", &known)
            .unwrap()
            .into_iter()
            .map(|one| (one.name, one.sha, one.web, one.used))
            .collect();
    assert_eq!(
        listed,
        vec![
            (
                "acme/money-lib".to_string(),
                "aaaa1111".to_string(),
                Some("https://github.com/acme/money-lib".to_string()),
                true
            ),
            (
                "ghe.test/acme/billing".to_string(),
                "bbbb2222".to_string(),
                Some("https://ghe.test/acme/billing".to_string()),
                true
            ),
        ]
    );
}

#[test]
fn a_repo_read_outside_the_reference_repos_is_never_marked_changed() {
    let world = World::new("refschange-read-unchanged");
    read_note(
        &world,
        &json!({"acme/money-lib": {"src/lib.rs": "aaaa1111"}}),
    );
    let (_, read) = RefsChange::kept_reads(&world.conn, KEY).unwrap();
    let tips =
        std::collections::BTreeMap::from([("architecture".to_string(), "dddd4444".to_string())]);
    let state_dir = world.state_dir();
    assert!(RefsChange::changes(&state_dir, None, &read, &tips).is_empty());
}

#[test]
fn refs_watch_skips_diff_on_second_round_at_same_tip_and_diffs_on_new_tip() {
    use prw_core::git::MockGit;
    use std::collections::HashMap;

    let mut world = World::new("refschange-checked-tip");
    let state_dir = world.state_dir();
    let repo_dir = world.dir.join("arch");
    fs::create_dir_all(repo_dir.join(".git")).unwrap();
    let folder = repo_dir.to_string_lossy().to_string();
    fs::write(
        state_dir.config(),
        json!({"me": "me", "reference_repos": [&folder]}).to_string(),
    )
    .unwrap();
    fs::write(
        state_dir.join("refs.json"),
        json!({
            &folder: {
                "name": "arch",
                "path": &folder,
                "kind": "git",
                "branch": "main",
                "sha": "22222222222222",
                "web": "https://github.com/acme/arch",
                "remoteUrl": "git@github.com:acme/arch.git",
                "fetchedAt": "2026-12-19T10:00:00Z",
                "error": null,
                "failedAt": null
            }
        })
        .to_string(),
    )
    .unwrap();

    world.picture(&Picture {
        key: KEY.into(),
        head: "abc1230".parse().ok(),
        ..Picture::default()
    });
    world.ctx(|_, _, _, ctx| {
        PrivateHead::set(ctx.conn, KEY, "abc1230").unwrap();
        keep::Keep::on(ctx.conn)
            .note_put(
                READ,
                KEY,
                &json!({
                    "head": "abc1230",
                    "reads": {"arch": {"docs/a.md": "11111111111111"}}
                })
                .to_string(),
            )
            .unwrap();
    });

    let tips = HashMap::from([(
        "https://github.com/acme/arch".to_string(),
        "22222222222222".to_string(),
    )]);

    let unread = HashSet::new();
    let mut first_git = MockGit::default();
    first_git.expect_has_commit().returning(|_, _| true);
    first_git
        .expect_changed()
        .times(1)
        .returning(|_, _, _| Ok(vec!["docs/other.md".into()]));
    world.ctx(|_, _, _, ctx| {
        RefsChange::watch_with(
            ctx,
            &state_dir,
            Some(&first_git),
            Err(SignedOut::NothingSaved),
            &tips,
            &unread,
        )
        .unwrap();
    });
    assert_eq!(RefsChange::marked(&world.conn, KEY).unwrap(), None);

    let mut second_git = MockGit::default();
    second_git.expect_changed().times(0);
    world.ctx(|_, _, _, ctx| {
        RefsChange::watch_with(
            ctx,
            &state_dir,
            Some(&second_git),
            Err(SignedOut::NothingSaved),
            &tips,
            &unread,
        )
        .unwrap();
    });
    assert_eq!(RefsChange::marked(&world.conn, KEY).unwrap(), None);

    let moved_tips = HashMap::from([(
        "https://github.com/acme/arch".to_string(),
        "33333333333333".to_string(),
    )]);
    let mut moved_git = MockGit::default();
    moved_git.expect_prefix().returning(|_| Ok(String::new()));
    moved_git
        .expect_remote_url()
        .returning(|_| Some("git@github.com:acme/arch.git".into()));
    moved_git
        .expect_default_branch()
        .returning(|_| "main".into());
    moved_git
        .expect_fetch_ref()
        .times(1)
        .returning(|_, _| Ok(()));
    let fetched = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let fetched_read = std::sync::Arc::clone(&fetched);
    moved_git
        .expect_resolve()
        .returning(move |_, name| match name {
            "refs/remotes/origin/main" => "22222222222222".parse().ok(),
            "refs/remotes/origin/main^{commit}" => {
                if fetched_read.swap(true, std::sync::atomic::Ordering::SeqCst) {
                    "33333333333333".parse().ok()
                } else {
                    "22222222222222".parse().ok()
                }
            }
            _ => None,
        });
    moved_git.expect_has_commit().returning(|_, _| true);
    moved_git
        .expect_changed()
        .times(1)
        .returning(|_, _, _| Ok(vec!["docs/a.md".into()]));
    world.ctx(|_, _, _, ctx| {
        RefsChange::watch_with(
            ctx,
            &state_dir,
            Some(&moved_git),
            Err(SignedOut::NothingSaved),
            &moved_tips,
            &unread,
        )
        .unwrap();
    });
    assert_eq!(
        RefsChange::marked(&world.conn, KEY).unwrap().as_deref(),
        Some("arch changed")
    );
}

#[test]
fn refs_watch_runs_one_diff_when_two_prs_share_repo_commit_and_tip() {
    use prw_core::git::MockGit;
    use std::collections::HashMap;

    let mut world = World::new("refschange-dedup-diff");
    let state_dir = world.state_dir();
    let repo_dir = world.dir.join("arch");
    fs::create_dir_all(repo_dir.join(".git")).unwrap();
    let folder = repo_dir.to_string_lossy().to_string();
    fs::write(
        state_dir.config(),
        json!({"me": "me", "reference_repos": [&folder]}).to_string(),
    )
    .unwrap();
    fs::write(
        state_dir.join("refs.json"),
        json!({
            &folder: {
                "name": "arch",
                "path": &folder,
                "kind": "git",
                "branch": "main",
                "sha": "22222222222222",
                "web": "https://github.com/acme/arch",
                "remoteUrl": "git@github.com:acme/arch.git",
                "fetchedAt": "2026-12-19T10:00:00Z",
                "error": null,
                "failedAt": null
            }
        })
        .to_string(),
    )
    .unwrap();

    let other_key = "acme/orders#2";
    for (pr_key, path) in [(KEY, "docs/a.md"), (other_key, "docs/b.md")] {
        world.picture(&Picture {
            key: pr_key.into(),
            head: "abc1230".parse().ok(),
            ..Picture::default()
        });
        world.ctx(|_, _, _, ctx| {
            PrivateHead::set(ctx.conn, pr_key, "abc1230").unwrap();
            keep::Keep::on(ctx.conn)
                .note_put(
                    READ,
                    pr_key,
                    &json!({
                        "head": "abc1230",
                        "reads": {"arch": {path: "11111111111111"}}
                    })
                    .to_string(),
                )
                .unwrap();
        });
    }

    let tips = HashMap::from([(
        "https://github.com/acme/arch".to_string(),
        "22222222222222".to_string(),
    )]);
    let mut git = MockGit::default();
    git.expect_has_commit().returning(|_, _| true);
    git.expect_changed()
        .times(1)
        .returning(|_, _, _| Ok(vec!["docs/a.md".into()]));

    let unread = HashSet::new();
    world.ctx(|_, _, _, ctx| {
        RefsChange::watch_with(
            ctx,
            &state_dir,
            Some(&git),
            Err(SignedOut::NothingSaved),
            &tips,
            &unread,
        )
        .unwrap();
    });
    assert_eq!(
        RefsChange::marked(&world.conn, KEY).unwrap().as_deref(),
        Some("arch changed")
    );
    assert_eq!(RefsChange::marked(&world.conn, other_key).unwrap(), None);
}

#[test]
fn a_review_that_ends_while_config_json_does_not_read_keeps_a_docs_files_own_mark() {
    let mut world = World::new("refschange-broken-finish");
    let state_dir = world.state_dir();
    let docs = state_dir.join("notes");
    fs::create_dir_all(&docs).unwrap();
    fs::write(docs.join("rules.md"), "rules\n").unwrap();
    let folder = docs.to_string_lossy().to_string();
    fs::write(
        state_dir.config(),
        json!({"me": "me", "reference_repos": [&folder]}).to_string(),
    )
    .unwrap();
    fs::write(
        state_dir.join("refs.json"),
        json!({&folder: {"name": "notes", "path": &folder, "kind": "docs", "sha": "folder-tip"}})
            .to_string(),
    )
    .unwrap();
    assert_eq!(RefRepos::of(&state_dir).folders().len(), 1);
    fs::write(state_dir.config(), r#"{"reference_repos": ["#).unwrap();
    read_note(&world, &json!({"notes": {"rules.md": "older"}}));

    world.ctx(|_, _, _, ctx| {
        keep::Keep::on(ctx.conn)
            .note_put(
                START,
                KEY,
                &json!({"to": {"notes": "folder-tip"}}).to_string(),
            )
            .unwrap();
        RefsChange::finish(ctx, &state_dir, KEY, "s1", "abc1230").unwrap();
    });

    let (_, read) = RefsChange::kept_reads(&world.conn, KEY).unwrap();
    assert_eq!(
        read["notes"]["rules.md"],
        Kind::Docs.read_at(&folder, "folder-tip", "rules.md")
    );
}
