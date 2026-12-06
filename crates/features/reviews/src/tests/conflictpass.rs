use mockall::predicate::eq;
use prw_core::branches::MockBranches;
use prw_core::git::MockGit;
use prw_pr::engine::PASS_SHORT;
use prw_pr::picture::Picture;
use std::path::Path;

use super::*;
use crate::sessionworld::{World, KEY};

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
    let branches = MockBranches::new();
    let pr: PrKey = KEY.parse().unwrap();
    w.ctx(|state_dir, _, _, ctx| {
        ConflictPass::of(state_dir, git, &branches).start(ctx, &orders(), &pr, "s1")
    })
}

fn clone_of(w: &World) -> std::path::PathBuf {
    w.dir.join("checkouts/.repos/orders")
}

fn reads_the_merge(git: &mut MockGit, files: &[&str]) {
    let files: Vec<String> = files.iter().map(|name| (*name).to_string()).collect();
    git.expect_fetch().returning(|_, _| Ok(()));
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
        .returning(move |_, _, _| Ok(("t1".into(), files.clone())));
    git.expect_resolve()
        .returning(|_, _| "a0a0a0a0a0a0a0a0".parse().ok());
}

#[test]
fn a_conflict_prints_both_sides_and_the_hunks_of_each_file_and_keeps_the_files() {
    let mut w = World::new("conflict-start");
    in_conflict(&w, true);
    let mut git = MockGit::new();
    reads_the_merge(&mut git, &["a.txt"]);
    let clone = clone_of(&w);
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
    assert!(out.starts_with("PR 301 of acme/orders: head a301aaaaaaaa, main a0a0a0a0a0a0, the PR's base on main b0b0b0b0b0b0.\nIn conflict: a.txt.\n"), "{out}");
    assert!(
        out.contains(
            "=== a.txt\n--- the PR's change (git diff b0b0b0b..a301aaa)\n+the PR's line\n"
        ),
        "{out}"
    );
    assert!(
        out.contains(
            "--- main's change since the PR's base (git diff b0b0b0b..main)\n+main's line\n"
        ),
        "{out}"
    );
    assert!(out.contains("    1  <<<<<<< main"), "{out}");
    assert_eq!(
        keep::Keep::on(&w.conn)
            .note_get("conflict-files", KEY)
            .unwrap()
            .as_deref(),
        Some("a.txt")
    );
}

#[test]
fn a_file_with_no_hunk_is_named_a_conflict_of_the_file_itself() {
    let mut w = World::new("conflict-whole");
    in_conflict(&w, true);
    let mut git = MockGit::new();
    reads_the_merge(&mut git, &["gone.txt"]);
    git.expect_path_diff()
        .returning(|_, _, _, _| Ok(String::new()));
    git.expect_show()
        .returning(|_, _, _| Err(prw_core::git::Failed::Said("no such path".into())));
    let out = start(&mut w, &git).unwrap();
    assert!(
        out.contains("(the file itself conflicts: deleted on one side, or added on both)"),
        "{out}"
    );
    assert!(
        out.contains("(git diff b0b0b0b..a301aaa)\n(none)\n"),
        "{out}"
    );
}

#[test]
fn a_merge_with_no_file_in_conflict_says_stop_and_keeps_nothing() {
    let mut w = World::new("conflict-clean");
    in_conflict(&w, true);
    let mut git = MockGit::new();
    reads_the_merge(&mut git, &[]);
    let out = start(&mut w, &git).unwrap();
    assert!(out.starts_with("PR 301 has no conflict with main now: stop with `prw review conflict-end orders 301 --none`."), "{out}");
    assert_eq!(
        keep::Keep::on(&w.conn)
            .note_get("conflict-files", KEY)
            .unwrap(),
        None
    );
}

#[test]
fn a_pr_github_sees_no_conflict_on_says_stop_and_reads_no_git() {
    let mut w = World::new("conflict-none");
    in_conflict(&w, false);
    let git = MockGit::new();
    let out = start(&mut w, &git).unwrap();
    assert!(
        out.starts_with("PR 301 has no conflict with main now"),
        "{out}"
    );
}

#[test]
fn a_diff_git_cannot_give_refuses_with_its_words() {
    let mut w = World::new("conflict-diff");
    in_conflict(&w, true);
    let mut git = MockGit::new();
    reads_the_merge(&mut git, &["a.txt"]);
    git.expect_path_diff()
        .returning(|_, _, _, _| Err(prw_core::git::Failed::Said("bad revision".into())));
    let failed = start(&mut w, &git).unwrap_err();
    assert!(failed.line.contains("bad revision"), "{}", failed.line);
}
