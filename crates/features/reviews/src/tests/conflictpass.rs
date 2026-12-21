use mockall::predicate::eq;
use prw_core::git::MockGit;
use prw_pr::engine::PASS_SHORT;
use prw_pr::picture::Picture;
use std::path::Path;

use super::*;
use crate::closes::Close;
use crate::sessionworld::{Mocks, World, KEY};

fn orders() -> Repo {
    Repo {
        repo: "acme/orders".parse().unwrap(),
        name: "orders".parse().unwrap(),
        host: String::new(),
        me: "me".parse().ok(),
        folder: String::new(),
    }
}

fn in_conflict(w: &World, conflicts: bool) {
    w.picture(&Picture {
        key: KEY.into(),
        main_diff: prw_pr::picture::MainDiff {
            conflicts,
            ..Default::default()
        },
        base: "main".into(),
        main: "main".into(),
        branch: "feature".into(),
        head: "a301aaaaaaaaaaaa".parse().ok(),
        ..Picture::default()
    });
    keep::Keep::on(&w.conn)
        .note_put(PASS_SHORT, KEY, "conflict\ta301")
        .unwrap();
    std::fs::create_dir_all(w.dir.join("checkouts/.repos/orders/.git")).unwrap();
}

fn start(w: &mut World, git: &MockGit) -> Result<String, Failure> {
    let pr: PrKey = KEY.parse().unwrap();
    let branches = Mocks::default().host;
    w.ctx(|state_dir, _, _, ctx| {
        ConflictPass::of(state_dir, git, &branches).start(ctx, &orders(), &pr, "s1")
    })
}

fn end(w: &mut World, none: bool) -> Result<String, Failure> {
    let pr: PrKey = KEY.parse().unwrap();
    let host = Mocks::default().host;
    w.ctx(|state_dir, sessions, programs, ctx| {
        let close = Close::of(state_dir, sessions, programs);
        let post = ShortPost::of(state_dir, Some(&host), &|_| {}, &close);
        ConflictPass::end(ctx, &post, &orders(), &pr, "s1", none)
    })
}

#[test]
fn conflict_start_shell_persists_notes_and_formats_diffs() {
    let mut w = World::new("conflict-start-shell");
    in_conflict(&w, true);
    let mut git = MockGit::new();
    git.expect_fetch().returning(|_, _| Ok(()));
    git.expect_has_commit().returning(|_, _| true);
    git.expect_merge_base()
        .with(
            mockall::predicate::always(),
            eq("refs/remotes/origin/main"),
            eq("a301aaaaaaaaaaaa"),
        )
        .returning(|_, _, _| Ok("b0b0b0b0b0b0b0".parse().unwrap()));
    git.expect_merge_tree()
        .with(
            mockall::predicate::always(),
            eq("refs/remotes/origin/main"),
            eq("a301aaaaaaaaaaaa"),
        )
        .returning(|_, _, _| Ok(("t1".into(), vec!["a.txt".to_string()])));
    git.expect_resolve()
        .returning(|_, _| "a0a0a0a0a0a0a0a0".parse().ok());
    let clone = w.dir.join("checkouts/.repos/orders");
    git.expect_path_diff()
        .withf(move |dir: &Path, old, new, path| {
            dir == clone && old == "b0b0b0b0b0b0b0" && path == "a.txt" && new == "a301aaaaaaaaaaaa"
        })
        .returning(|_, _, _, _| Ok("+the PR's line\n".into()));
    git.expect_path_diff()
        .withf(|_, _, new: &str, _| new == "refs/remotes/origin/main")
        .returning(|_, _, _, _| Ok("+main's line\n".into()));
    git.expect_show()
        .with(mockall::predicate::always(), eq("t1"), eq("a.txt"))
        .returning(|_, _, _| {
            Ok("<<<<<<< main\nmain's line\n=======\nthe PR's line\n>>>>>>> pr\n".into())
        });
    let out = start(&mut w, &git).unwrap();
    assert!(out.contains("=== a.txt"), "{out}");
    assert_eq!(
        keep::Keep::on(&w.conn)
            .note_get("conflict-files", KEY)
            .unwrap()
            .as_deref(),
        Some("a.txt")
    );
    assert_eq!(
        keep::Keep::on(&w.conn)
            .note_get("conflict-base", KEY)
            .unwrap()
            .as_deref(),
        Some("main")
    );
}

#[test]
fn conflict_end_shell_validates_and_respects_none() {
    let mut w = World::new("conflict-end-refuses");
    in_conflict(&w, true);
    let failed = end(&mut w, false).unwrap_err();
    assert!(failed.line.contains("conflict-start"), "{}", failed.line);
    assert!(end(&mut w, true).unwrap().contains("nothing posted"));

    let mut clean = World::new("conflict-end-resolved");
    in_conflict(&clean, false);
    assert_eq!(
        end(&mut clean, false).unwrap(),
        "no conflict with main any more: nothing posted\n"
    );
}
