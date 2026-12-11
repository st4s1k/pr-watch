use mockall::predicate::eq;
use prw_core::git::MockGit;
use prw_core::githost::MockGitHost;
use prw_pr::engine::PASS_SHORT;
use prw_pr::picture::Picture;
use std::path::Path;

use super::*;
use crate::closes::Close;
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
    in_conflict_on(w, conflicts, "main");
}

fn in_conflict_on(w: &World, conflicts: bool, base: &str) {
    w.picture(&Picture {
        key: KEY.into(),
        main_diff: prw_pr::picture::MainDiff {
            conflicts,
            ..Default::default()
        },
        base: base.into(),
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
    start_on(w, git, &MockGitHost::new())
}

fn start_on(w: &mut World, git: &MockGit, branches: &MockGitHost) -> Result<String, Failure> {
    let pr: PrKey = KEY.parse().unwrap();
    w.ctx(|state_dir, _, _, ctx| {
        ConflictPass::of(state_dir, git, branches).start(ctx, &orders(), &pr, "s1")
    })
}

fn end(w: &mut World, none: bool) -> Result<String, Failure> {
    let pr: PrKey = KEY.parse().unwrap();
    let writes = MockGitHost::new();
    w.ctx(|state_dir, sessions, programs, ctx| {
        let close = Close::of(state_dir, sessions, programs);
        let post = ShortPost::of(state_dir, None, Some(&writes), &close);
        ConflictPass::end(ctx, &post, &orders(), &pr, "s1", none)
    })
}

fn clone_of(w: &World) -> std::path::PathBuf {
    w.dir.join("checkouts/.repos/orders")
}

fn reads_the_merge(git: &mut MockGit, files: &[&str]) {
    git.expect_fetch().returning(|_, _| Ok(()));
    merges_with_main(git, files);
}

fn merges_with_main(git: &mut MockGit, files: &[&str]) {
    let files: Vec<String> = files.iter().map(|name| (*name).to_string()).collect();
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
    assert!(out.starts_with("PR 301 has no conflict with main now: stop with `pr-watch review conflict-end orders 301 --none`."), "{out}");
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

#[test]
fn a_pr_whose_parent_merged_and_its_branch_went_compares_with_main() {
    let mut w = World::new("conflict-parent-merged");
    in_conflict_on(&w, true, "feature/API-6189");
    let mut branches = MockGitHost::new();
    branches
        .expect_base_merged()
        .with(mockall::predicate::always(), eq("feature/API-6189"))
        .returning(|_, _| Ok(true));
    let mut git = MockGit::new();
    git.expect_fetch()
        .withf(|_, specs: &[String]| {
            specs.iter().all(|spec| !spec.contains("API-6189"))
                && specs
                    .iter()
                    .any(|spec| spec.ends_with("refs/remotes/origin/main"))
        })
        .returning(|_, _| Ok(()));
    merges_with_main(&mut git, &["a.txt"]);
    git.expect_path_diff()
        .returning(|_, _, _, _| Ok(String::new()));
    git.expect_show().returning(|_, _, _| Ok(String::new()));
    let out = start_on(&mut w, &git, &branches).unwrap();
    assert!(
        out.contains(", main a0a0a0a0a0a0, the PR's base on main "),
        "{out}"
    );
    assert!(out.contains("(git diff b0b0b0b..main)"), "{out}");
}

#[test]
fn a_stacked_pr_names_its_parent_branch_as_the_base_it_compared() {
    let mut w = World::new("conflict-parent-open");
    in_conflict_on(&w, true, "feature/API-6189");
    let mut branches = MockGitHost::new();
    branches.expect_base_merged().returning(|_, _| Ok(false));
    let mut git = MockGit::new();
    git.expect_fetch().returning(|_, _| Ok(()));
    git.expect_has_commit().returning(|_, _| true);
    let parent = "refs/remotes/origin/feature/API-6189";
    git.expect_merge_base()
        .with(
            mockall::predicate::always(),
            eq(parent),
            eq("a301aaaaaaaaaaaa"),
        )
        .returning(|_, _, _| Ok("b0b0b0b0b0b0b0".parse().unwrap()));
    git.expect_merge_tree()
        .with(
            mockall::predicate::always(),
            eq(parent),
            eq("a301aaaaaaaaaaaa"),
        )
        .returning(|_, _, _| Ok(("t1".into(), vec!["a.txt".to_string()])));
    git.expect_resolve()
        .returning(|_, _| "a0a0a0a0a0a0a0a0".parse().ok());
    git.expect_path_diff()
        .returning(|_, _, _, _| Ok(String::new()));
    git.expect_show().returning(|_, _, _| Ok(String::new()));
    let out = start_on(&mut w, &git, &branches).unwrap();
    assert!(
        out.contains(", feature/API-6189 a0a0a0a0a0a0, the PR's base on feature/API-6189 "),
        "{out}"
    );
    assert!(
        out.contains("(git diff b0b0b0b..feature/API-6189)"),
        "{out}"
    );
}

#[test]
fn a_force_pushed_head_falls_back_to_the_fetched_branch_tip() {
    let mut w = World::new("conflict-force-pushed");
    in_conflict(&w, true);
    let mut git = MockGit::new();
    git.expect_fetch().returning(|_, _| Ok(()));
    git.expect_has_commit().returning(|_, _| false);
    git.expect_resolve()
        .with(
            mockall::predicate::always(),
            eq("refs/remotes/origin/feature"),
        )
        .returning(|_, _| "f404ffffffffffff".parse().ok());
    git.expect_resolve()
        .with(mockall::predicate::always(), eq("refs/remotes/origin/main"))
        .returning(|_, _| "a0a0a0a0a0a0a0a0".parse().ok());
    git.expect_merge_base()
        .with(
            mockall::predicate::always(),
            eq("refs/remotes/origin/main"),
            eq("f404ffffffffffff"),
        )
        .returning(|_, _, _| Ok("b0b0b0b0b0b0b0".parse().unwrap()));
    git.expect_merge_tree()
        .with(
            mockall::predicate::always(),
            eq("refs/remotes/origin/main"),
            eq("f404ffffffffffff"),
        )
        .returning(|_, _, _| Ok(("t1".into(), vec!["a.txt".to_string()])));
    git.expect_path_diff()
        .withf(|_, _, new: &str, _| new == "f404ffffffffffff")
        .returning(|_, _, _, _| Ok("+rebased line\n".into()));
    git.expect_path_diff()
        .withf(|_, _, new: &str, _| new == "refs/remotes/origin/main")
        .returning(|_, _, _, _| Ok("+main's line\n".into()));
    git.expect_show().returning(|_, _, _| {
        Ok("<<<<<<< main\nmain's line\n=======\nrebased line\n>>>>>>> pr\n".into())
    });
    let out = start(&mut w, &git).unwrap();
    assert!(
        out.starts_with("PR 301 of acme/orders: head f404ffffffff, main a0a0a0a0a0a0,"),
        "{out}"
    );
    assert!(out.contains("(git diff b0b0b0b..f404fff)"), "{out}");
    assert_eq!(
        keep::Keep::on(&w.conn)
            .note_get("conflict-files", KEY)
            .unwrap()
            .as_deref(),
        Some("a.txt")
    );
}

#[test]
fn a_missing_head_with_no_fetched_branch_refuses() {
    let mut w = World::new("conflict-missing-branch");
    in_conflict(&w, true);
    let mut git = MockGit::new();
    git.expect_fetch().returning(|_, _| Ok(()));
    git.expect_has_commit().returning(|_, _| false);
    git.expect_resolve()
        .with(
            mockall::predicate::always(),
            eq("refs/remotes/origin/feature"),
        )
        .returning(|_, _| None);
    let failed = start(&mut w, &git).unwrap_err();
    assert!(
        failed.line.contains("refs/remotes/origin/feature"),
        "{}",
        failed.line
    );
}

#[test]
fn conflict_end_without_recorded_files_refuses_while_pr_conflicts() {
    let mut w = World::new("conflict-end-refuses");
    in_conflict(&w, true);
    let failed = end(&mut w, false).unwrap_err();
    assert!(failed.line.contains("conflict-start"), "{}", failed.line);
    assert!(failed.line.contains("--none"), "{}", failed.line);
    assert_eq!(
        keep::Keep::on(&w.conn)
            .note_get(PASS_SHORT, KEY)
            .unwrap()
            .as_deref(),
        Some("conflict\ta301")
    );
}

#[test]
fn conflict_end_without_recorded_files_stops_when_pr_no_longer_conflicts() {
    let mut w = World::new("conflict-end-resolved");
    in_conflict(&w, false);
    let out = end(&mut w, false).unwrap();
    assert_eq!(out, "no conflict with main any more: nothing posted\n");
}

#[test]
fn conflict_end_with_none_stops_even_while_pr_conflicts() {
    let mut w = World::new("conflict-end-none");
    in_conflict(&w, true);
    let out = end(&mut w, true).unwrap();
    assert_eq!(out, "conflict pass ended; nothing posted\n");
}
