use std::path::PathBuf;

use mockall::predicate::eq;
use prw_core::filelock::FileLock;
use prw_core::git::{Failed, Files, MockGit};
use prw_core::githost::MockGitHost;
use prw_core::state::table_of;
use prw_pr::engine::PR;
use prw_pr::picture::Picture;
use prw_store::door::Call;
use prw_store::keep;
use prw_store::registry::Registry;
use prw_store::store;
use prw_store::testhelp::TestDb;
use serde_json::json;

use super::*;
use crate::flow::TABLE;
use crate::step::Step;

mod sweptcheckouts;

fn checked_out(name: &str) -> (PathBuf, StateDir, Db, PathBuf) {
    let root = std::env::temp_dir().join(format!("prw-cleanup-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let dir = StateDir::new(&root);
    let folder = dir.ticket_worktree(&"orders".parse().unwrap(), &"PRJ-1".parse().unwrap());
    let clone = dir.checkouts().join(".repos").join("orders");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join(".git"), "gitdir: elsewhere").unwrap();
    std::fs::create_dir_all(clone.join(".git")).unwrap();
    std::fs::write(
        dir.config(),
        json!({"repos": [{"repo": "acme/orders", "name": "orders"}]}).to_string(),
    )
    .unwrap();
    let conn = store::open(&dir.db()).unwrap();
    (root, dir, conn, folder)
}

fn env(name: &str) -> (PathBuf, StateDir, Db, PathBuf) {
    let (root, dir, mut conn, folder) = checked_out(name);
    let mut reg = Registry::default();
    reg.add(table_of::<Step>());
    for event in [
        "plan",
        "written",
        "build_it",
        "test",
        "pr_opened",
        "merged",
        "delivered",
        "in_jira",
    ] {
        Call {
            tbl: TABLE,
            key: "PRJ-1",
            event,
            by: match event {
                "build_it" => "you",
                "merged" | "in_jira" => "check",
                _ => "session:p",
            },
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(&mut conn, &reg, 1_000_000)
        .unwrap();
    }
    keep_pr(&conn, "orders#10", "PRJ-1", true);
    works_in(&mut conn, "PRJ-1", "orders", &folder);
    (root, dir, conn, folder)
}

fn keep_pr(conn: &Db, key: &str, ticket: &str, merged: bool) {
    let pic = Picture {
        mine: true,
        ticket: ticket.parse().ok(),
        merged,
        closed: merged,
        ..Picture::default()
    };
    keep::Keep::on(conn)
        .put_picture(PR, key, 1_000_000, &serde_json::to_string(&pic).unwrap())
        .unwrap();
}

fn cleaned_up_at(
    dir: &StateDir,
    conn: &mut Db,
    now: i64,
    setup: impl FnOnce(&mut MockGit),
) -> Vec<String> {
    let mut git = MockGit::new();
    setup(&mut git);
    Cleanup {
        state_dir: dir,
        git: Some(&git),
        branches: Some(&MockGitHost::new()),
        now,
    }
    .run(conn)
}

fn cleaned_up(dir: &StateDir, conn: &mut Db, setup: impl FnOnce(&mut MockGit)) -> Vec<String> {
    cleaned_up_at(dir, conn, 1_000_000, setup)
}

fn holds_nothing(git: &mut MockGit) {
    git.expect_files().returning(|_, _| Ok(Vec::new()));
    git.expect_unbranched().returning(|_| Ok(false));
    git.expect_rebase_open().returning(|_| Ok(false));
}

fn clean(git: &mut MockGit) {
    holds_nothing(git);
    git.expect_drop_clean_worktree().returning(|_, gone| {
        std::fs::remove_dir_all(gone).unwrap();
        Ok(())
    });
}

#[test]
fn clean_ended_checkout_is_removed_and_work_folder_is_cleared() {
    let (root, dir, mut conn, folder) = env("clean");

    let lines = cleaned_up(&dir, &mut conn, |git| {
        git.expect_files()
            .times(1)
            .with(eq(folder.clone()), eq(Files::Changed))
            .returning(|_, _| Ok(Vec::new()));
        git.expect_unbranched()
            .times(1)
            .with(eq(folder.clone()))
            .returning(|_| Ok(false));
        git.expect_rebase_open()
            .times(1)
            .with(eq(folder.clone()))
            .returning(|_| Ok(false));
        git.expect_drop_clean_worktree()
            .times(1)
            .with(
                eq(dir.checkouts().join(".repos").join("orders")),
                eq(folder.clone()),
            )
            .returning(|_, _| Ok(()));
    });

    assert_eq!(
        lines,
        vec!["PRJ-1: its checkout in orders is removed, its PRs ended"]
    );
    assert_eq!(Work::of(&conn, "PRJ-1").unwrap().folder, "");
    drop(conn);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_checkout_stays_when_the_sessions_cannot_be_read() {
    let (root, dir, mut conn, folder) = env("no-sessions");

    TestDb::rename_table(&dir.db(), "sessions", "sessions_gone").unwrap();
    let lines = cleaned_up(&dir, &mut conn, clean);
    TestDb::rename_table(&dir.db(), "sessions_gone", "sessions").unwrap();

    assert!(folder.is_dir(), "the checkout is gone: {lines:?}");
    assert_eq!(
        Work::of(&conn, "PRJ-1").unwrap().folder,
        folder.display().to_string()
    );
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        lines[0].starts_with("checkouts stay: the sessions could not be read: ")
            && lines[0].contains("no such table: sessions"),
        "{lines:?}"
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn dirty_checkout_including_untracked_file_stays_in_place() {
    let (root, dir, mut conn, folder) = env("dirty");

    let lines = cleaned_up(&dir, &mut conn, |git| {
        git.expect_files()
            .times(1)
            .with(eq(folder.clone()), eq(Files::Changed))
            .returning(|_, _| Ok(vec!["notes.txt".into()]));
    });

    assert_eq!(lines, Vec::<String>::new());
    assert_eq!(
        Work::of(&conn, "PRJ-1").unwrap().folder,
        folder.display().to_string()
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(root);
}

fn left_by_a_move(name: &str) -> (PathBuf, StateDir, Db, PathBuf) {
    let (root, dir, mut conn, folder) = checked_out(name);
    let at = dir.ticket_worktree(&"billing".parse().unwrap(), &"PRJ-1".parse().unwrap());
    works_in(&mut conn, "PRJ-1", "billing", &at);
    keep::Keep::on(&conn)
        .note_put("ticket-left", "PRJ-1/orders", &folder.display().to_string())
        .unwrap();
    (root, dir, conn, folder)
}

fn works_in(conn: &mut Db, key: &str, repo: &str, folder: &Path) {
    Work {
        repo: repo.into(),
        folder: folder.display().to_string(),
        branch: String::new(),
    }
    .keep(conn, key)
    .unwrap();
}

fn runs(conn: &mut Db, id: &str, host: &str, folder: &Path) {
    let id: prw_types::SessionId = id.parse().unwrap();
    let record = Record {
        key: prw_sessions::SessionKey::parse("PRJ-1"),
        folder: folder.display().to_string(),
        ..Record::new(host.parse().unwrap())
    };
    Record::claim(conn, &record, false).unwrap();
    if id != record.id {
        Record::rename(conn, &record.id, &id).unwrap();
    }
}

fn noted(conn: &Db) -> bool {
    keep::Keep::on(conn)
        .note_get("ticket-left", "PRJ-1/orders")
        .unwrap()
        .is_some()
}

fn holds(git: &mut MockGit, folder: &Path, changed: &'static [&'static str], unpushed: bool) {
    git.expect_files()
        .times(1)
        .with(eq(folder.to_path_buf()), eq(Files::Changed))
        .returning(move |_, _| Ok(changed.iter().map(ToString::to_string).collect()));
    git.expect_unpushed()
        .times(usize::from(changed.is_empty()))
        .with(eq(folder.to_path_buf()))
        .returning(move |_| Ok(unpushed));
}

#[test]
fn a_clean_checkout_a_move_left_is_removed_once_without_force() {
    let (root, dir, mut conn, folder) = left_by_a_move("left-clean");

    let lines = cleaned_up(&dir, &mut conn, |git| {
        holds(git, &folder, &[], false);
        git.expect_drop_clean_worktree()
            .times(1)
            .with(
                eq(dir.checkouts().join(".repos").join("orders")),
                eq(folder.clone()),
            )
            .returning(|_, _| Ok(()));
    });

    assert_eq!(lines, ["PRJ-1: its checkout in orders is removed"]);
    assert!(!noted(&conn));
    assert_eq!(cleaned_up(&dir, &mut conn, |_| {}), Vec::<String>::new());
    drop(conn);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_checkout_a_move_left_with_work_of_its_own_stays_and_is_asked_once() {
    for (name, changed, unpushed, why) in [
        ("left-changed", &["a.txt"][..], false, "it has a change"),
        (
            "left-unpushed",
            &[][..],
            true,
            "it has a commit on no remote branch",
        ),
    ] {
        let (root, dir, mut conn, folder) = left_by_a_move(name);

        let lines = cleaned_up(&dir, &mut conn, |git| {
            holds(git, &folder, changed, unpushed);
        });

        assert_eq!(
            lines,
            [format!(
                "PRJ-1: its old checkout in orders stays, {why}: {}",
                folder.display()
            )]
        );
        assert!(folder.is_dir());
        assert_eq!(cleaned_up(&dir, &mut conn, |_| {}), Vec::<String>::new());
        drop(conn);
        let _ = std::fs::remove_dir_all(root);
    }
}

#[test]
fn a_removal_git_refuses_leaves_the_old_checkout_for_good() {
    let (root, dir, mut conn, folder) = left_by_a_move("left-refused");

    let lines = cleaned_up(&dir, &mut conn, |git| {
        holds(git, &folder, &[], false);
        lists(git, &folder);
        git.expect_files()
            .with(eq(folder.clone()), eq(Files::Deleted))
            .returning(|_, _| Ok(Vec::new()));
        git.expect_drop_clean_worktree()
            .times(1)
            .returning(|_, _| Err(Failed::Said("it is locked".into())));
    });

    assert_eq!(
        lines,
        [format!(
            "PRJ-1: its old checkout in orders stays, git would not remove it (it is locked): {}",
            folder.display()
        )]
    );
    assert!(folder.is_dir());
    assert!(!noted(&conn));
    drop(conn);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_checkout_a_move_left_waits_while_something_still_works_in_it_also_when_half_removed() {
    type Setup = fn(&mut Db, &Path);
    let cases: [(&str, Setup); 4] = [
        ("left-session", |conn, folder| {
            runs(conn, "PRJ-1-orders-plan", "PRJ-1-orders-plan", folder);
        }),
        ("left-not-restarted", |conn, _| {
            runs(
                conn,
                "PRJ-1-billing-plan",
                "PRJ-1-orders-plan",
                Path::new("/tmp/claude-1000/billing"),
            );
        }),
        ("left-work", |conn, folder| {
            works_in(conn, "PRJ-1", "orders", folder);
        }),
        ("left-part", |conn, folder| {
            works_in(conn, "PRJ-1@orders", "orders", folder);
        }),
    ];
    for ((name, setup), half) in cases
        .into_iter()
        .flat_map(|case| [(case, false), (case, true)])
    {
        let (root, dir, mut conn, folder) = left_by_a_move(name);
        if half {
            cut_off(&dir, &mut conn, &folder);
        }
        setup(&mut conn, &folder);

        let lines = cleaned_up(&dir, &mut conn, |_| {});

        assert_eq!(lines, Vec::<String>::new(), "{name}");
        assert!(folder.is_dir(), "{name}");
        assert!(noted(&conn), "{name}");
        drop(conn);
        let _ = std::fs::remove_dir_all(root);
    }
}

#[test]
fn a_git_read_that_fails_keeps_the_old_checkout_for_the_next_check() {
    type Setup = fn(&mut MockGit);
    let cases: [(&str, Setup); 3] = [
        ("left-nostatus", |git| {
            git.expect_files().returning(|_, _| Err(Failed::TimedOut));
        }),
        ("left-nolog", |git| {
            git.expect_files().returning(|_, _| Ok(Vec::new()));
            git.expect_unpushed().returning(|_| Err(Failed::TimedOut));
        }),
        ("left-slow", |git| {
            git.expect_files().returning(|_, _| Ok(Vec::new()));
            git.expect_unpushed().returning(|_| Ok(false));
            git.expect_drop_clean_worktree()
                .returning(|_, _| Err(Failed::TimedOut));
        }),
    ];
    for (name, setup) in cases {
        let (root, dir, mut conn, folder) = left_by_a_move(name);

        let lines = cleaned_up(&dir, &mut conn, setup);

        assert_eq!(
            lines,
            ["PRJ-1: its old checkout in orders is asked again: git took too long"],
            "{name}"
        );
        assert!(folder.is_dir(), "{name}");
        assert!(noted(&conn), "{name}");
        drop(conn);
        let _ = std::fs::remove_dir_all(root);
    }
}

#[test]
fn a_note_that_names_no_checkout_to_remove_is_dropped_and_no_folder_is_touched() {
    for (name, note, gone) in [
        ("left-gone", "PRJ-1/orders", true),
        ("left-unwatched", "PRJ-1/tools", false),
        ("left-nokey", "what/orders", false),
        ("left-noslash", "PRJ-1", false),
    ] {
        let (root, dir, mut conn, folder) = left_by_a_move(name);
        let kept = keep::Keep::on(&conn);
        kept.note_del("ticket-left", "PRJ-1/orders").unwrap();
        kept.note_put("ticket-left", note, &folder.display().to_string())
            .unwrap();
        if gone {
            std::fs::remove_dir_all(&folder).unwrap();
        }

        let lines = cleaned_up(&dir, &mut conn, |_| {});

        assert_eq!(lines, Vec::<String>::new(), "{name}");
        assert_eq!(folder.is_dir(), !gone, "{name}");
        assert_eq!(
            keep::Keep::on(&conn).notes("ticket-left").unwrap(),
            [],
            "{name}"
        );
        drop(conn);
        let _ = std::fs::remove_dir_all(root);
    }
}

fn lists(git: &mut MockGit, folder: &Path) {
    let at = folder.to_path_buf();
    git.expect_worktrees()
        .returning(move |_| Ok(vec![(at.clone(), None)]));
}

fn half_gone(git: &mut MockGit, folder: &Path, changed: &'static [&'static str], unpushed: bool) {
    lists(git, folder);
    git.expect_files().returning(move |_, which| {
        let named = match which {
            Files::Deleted => &["a.txt"][..],
            Files::Changed => changed,
            Files::Unmerged | Files::Unsaved | Files::Staged | Files::Replayed | Files::Tracked => {
                &[][..]
            }
        };
        Ok(named.iter().map(ToString::to_string).collect())
    });
    git.expect_unpushed().returning(move |_| Ok(unpushed));
}

fn cut_off(dir: &StateDir, conn: &mut Db, folder: &Path) {
    let lines = cleaned_up(dir, conn, |git| {
        holds(git, folder, &[], false);
        git.expect_drop_clean_worktree()
            .times(1)
            .returning(|_, _| Err(Failed::Halted("PR Watch stops".into())));
    });
    assert_eq!(
        lines,
        ["PRJ-1: its old checkout in orders is asked again: PR Watch stops"]
    );
}

#[test]
fn a_removal_that_was_cut_off_is_finished_at_the_next_check() {
    let (root, dir, mut conn, folder) = left_by_a_move("left-cut");
    cut_off(&dir, &mut conn, &folder);

    let lines = cleaned_up(&dir, &mut conn, |git| {
        half_gone(git, &folder, &["a.txt"], false);
        git.expect_remove_worktree()
            .times(1)
            .with(
                eq(dir.checkouts().join(".repos").join("orders")),
                eq(folder.clone()),
            )
            .returning(|_, gone| {
                std::fs::remove_dir_all(gone).unwrap();
                Ok(())
            });
    });

    assert_eq!(lines, ["PRJ-1: its checkout in orders is removed"]);
    assert!(!folder.exists());
    assert!(!noted(&conn));
    drop(conn);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_ticket_that_moves_back_while_its_old_checkout_is_asked_keeps_it() {
    let (root, dir, mut conn, folder) = left_by_a_move("left-back");

    let lines = cleaned_up(&dir, &mut conn, |git| {
        let (db, back) = (dir.db(), folder.clone());
        git.expect_files().returning(|_, _| Ok(Vec::new()));
        git.expect_unpushed().times(1).returning(move |_| {
            let mut other = store::open(&db).unwrap();
            works_in(&mut other, "PRJ-1", "orders", &back);
            runs(&mut other, "PRJ-1-orders-plan", "PRJ-1-orders-plan", &back);
            Ok(false)
        });
        git.expect_drop_clean_worktree().times(0);
    });

    assert_eq!(lines, Vec::<String>::new());
    assert!(folder.is_dir());
    drop(conn);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_half_removed_checkout_with_work_of_a_person_stays_and_is_removed_once_that_is_gone() {
    for (name, changed, unpushed, why) in [
        (
            "half-changed",
            &["a.txt", "notes.txt"][..],
            false,
            "it has a change",
        ),
        (
            "half-unpushed",
            &["a.txt"][..],
            true,
            "it has a commit on no remote branch",
        ),
    ] {
        let (root, dir, mut conn, folder) = left_by_a_move(name);
        cut_off(&dir, &mut conn, &folder);

        let lines = cleaned_up(&dir, &mut conn, |git| {
            half_gone(git, &folder, changed, unpushed);
        });

        assert_eq!(
            lines,
            [format!(
                "PRJ-1: its old checkout in orders is half removed and stays, {why}: {}",
                folder.display()
            )]
        );
        assert!(folder.is_dir(), "{name}");
        let lines = cleaned_up(&dir, &mut conn, |git| {
            half_gone(git, &folder, &["a.txt"], false);
            git.expect_remove_worktree()
                .times(1)
                .returning(|_, _| Ok(()));
        });
        assert_eq!(lines, ["PRJ-1: its checkout in orders is removed"]);
        assert!(!noted(&conn), "{name}");
        drop(conn);
        let _ = std::fs::remove_dir_all(root);
    }
}

#[test]
fn a_removal_git_gave_up_half_way_is_finished_at_the_next_check() {
    let (root, dir, mut conn, folder) = left_by_a_move("left-half");

    let lines = cleaned_up(&dir, &mut conn, |git| {
        holds(git, &folder, &[], false);
        git.expect_worktrees().returning(|_| Ok(Vec::new()));
        git.expect_drop_clean_worktree()
            .times(1)
            .returning(|_, _| Err(Failed::Said("Directory not empty".into())));
    });

    assert_eq!(
        lines,
        ["PRJ-1: its old checkout in orders is asked again: Directory not empty"]
    );
    let lines = cleaned_up(&dir, &mut conn, |git| {
        git.expect_worktrees().returning(|_| Ok(Vec::new()));
        git.expect_repair_worktrees().returning(|_| Ok(()));
        git.expect_prune_worktrees().return_const(());
        git.expect_remove_worktree()
            .returning(|_, _| Err(Failed::Said("not a working tree".into())));
    });
    assert_eq!(lines, ["PRJ-1: its checkout in orders is removed"]);
    assert!(!folder.exists());
    drop(conn);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn the_old_checkout_is_removed_while_no_other_work_can_take_its_repo() {
    let (root, dir, mut conn, folder) = left_by_a_move("left-alone");
    let lock = dir.checkouts().join(".repos/orders.lock");

    let lines = cleaned_up(&dir, &mut conn, |git| {
        holds(git, &folder, &[], false);
        git.expect_drop_clean_worktree()
            .times(1)
            .returning(move |_, _| {
                assert!(FileLock::try_take(&lock).unwrap().is_none());
                Ok(())
            });
    });

    assert_eq!(lines, ["PRJ-1: its checkout in orders is removed"]);
    drop(conn);
    let _ = std::fs::remove_dir_all(root);
}
