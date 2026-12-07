use std::path::PathBuf;

use mockall::predicate::eq;
use prw_core::branches::MockBranches;
use prw_core::git::{Files, MockGit};
use prw_core::state::table_of;
use prw_core::table::Registry;
use prw_pr::engine::PR;
use prw_pr::picture::Picture;
use prw_store::door::Call;
use prw_store::keep;
use prw_store::store;
use serde_json::json;

use super::*;
use crate::flow::TABLE;
use crate::step::Step;

fn env(name: &str) -> (PathBuf, StateDir, Connection, PathBuf) {
    let root = std::env::temp_dir().join(format!("prw-cleanup-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let dir = StateDir::new(&root);
    let folder = dir.ticket_worktree(&"orders".parse().unwrap(), &"PRJ-1".parse().unwrap());
    let clone = dir.checkouts().join(".repos").join("orders");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::create_dir_all(clone.join(".git")).unwrap();
    std::fs::write(
        dir.config(),
        json!({"repos": [{"repo": "acme/orders", "name": "orders"}]}).to_string(),
    )
    .unwrap();
    let mut conn = store::open(&dir.db()).unwrap();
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
    let pic = Picture {
        mine: true,
        ticket: "PRJ-1".parse().ok(),
        merged: true,
        closed: true,
        ..Picture::default()
    };
    keep::Keep::on(&conn)
        .put_picture(
            PR,
            "orders#10",
            1_000_000,
            &serde_json::to_string(&pic).unwrap(),
        )
        .unwrap();
    Work {
        repo: "orders".into(),
        folder: folder.display().to_string(),
        branch: String::new(),
    }
    .keep(&mut conn, "PRJ-1")
    .unwrap();
    (root, dir, conn, folder)
}

#[test]
fn clean_ended_checkout_is_removed_and_work_folder_is_cleared() {
    let (root, dir, mut conn, folder) = env("clean");
    let mut git = MockGit::new();
    git.expect_files()
        .times(1)
        .with(eq(folder.clone()), eq(Files::Changed))
        .returning(|_, _| Ok(Vec::new()));
    git.expect_remove_worktree()
        .times(1)
        .with(
            eq(dir.checkouts().join(".repos").join("orders")),
            eq(folder.clone()),
        )
        .returning(|_, _| Ok(()));
    let branches = MockBranches::new();

    let row = json!({"key": "PRJ-1"});
    let lines = Cleanup {
        state_dir: &dir,
        git: Some(&git),
        branches: Some(&branches),
    }
    .run(&mut conn, &[&row]);

    assert_eq!(lines, vec!["PRJ-1: its checkout in orders is removed"]);
    assert_eq!(Work::of(&conn, "PRJ-1").unwrap().folder, "");
    drop(conn);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn dirty_checkout_including_untracked_file_stays_in_place() {
    let (root, dir, mut conn, folder) = env("dirty");
    let mut git = MockGit::new();
    git.expect_files()
        .times(1)
        .with(eq(folder.clone()), eq(Files::Changed))
        .returning(|_, _| Ok(vec!["notes.txt".into()]));
    let branches = MockBranches::new();

    let row = json!({"key": "PRJ-1"});
    let lines = Cleanup {
        state_dir: &dir,
        git: Some(&git),
        branches: Some(&branches),
    }
    .run(&mut conn, &[&row]);

    assert_eq!(lines, Vec::<String>::new());
    assert_eq!(
        Work::of(&conn, "PRJ-1").unwrap().folder,
        folder.display().to_string()
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(root);
}
