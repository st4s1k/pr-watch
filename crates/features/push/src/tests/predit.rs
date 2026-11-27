use prw_core::branches::MockBranches;
use prw_core::github::{Edit, Wrote};
use prw_core::prreads::MockPrReads;
use prw_core::prwrites::MockPrWrites;
use prw_pr::picture::Picture;
use prw_pr::pr::Pr;
use serde_json::json;

use crate::pushworld::{picture, World, KEY, NOW};

use super::*;

fn asked(name: &str, kind: Kind, base: &str) -> World {
    let mut world = World::new(name);
    let under = Picture {
        base: base.into(),
        ..picture("head")
    };
    world.pr(KEY, Pr::Fixing, under);
    world.session("asker", kind);
    world
}

fn run(
    world: &mut World,
    edit: &Edit,
    branches: &MockBranches,
    writes: &MockPrWrites,
    reads: &MockPrReads,
) -> Result<String, Failure> {
    let state_dir = world.state_dir.clone();
    let pr: PrKey = KEY.parse().unwrap();
    Ask {
        ctx: &mut world.ctx(NOW),
        state_dir: &state_dir,
        pr: &pr,
        session: Some("asker"),
        branches,
        writes,
        reads,
    }
    .run(edit)
}

#[test]
fn a_base_under_a_merged_pr_is_refused_and_nothing_is_edited() {
    let mut world = asked("under-merged", Kind::Build, "feature/under");
    let mut branches = MockBranches::new();
    branches
        .expect_merged_under()
        .withf(|_, branch, default| branch == "feature/under" && default == "main")
        .returning(|_, _, _| Ok(Some((12, "abc".into()))));
    let edit = Edit {
        base: Some("main".into()),
        ..Edit::default()
    };
    let (writes, reads) = (MockPrWrites::new(), MockPrReads::new());
    let why = run(&mut world, &edit, &branches, &writes, &reads);
    let why = why.unwrap_err().line;
    assert!(why.starts_with("#12 merged"), "{why}");
}

#[test]
fn an_edit_is_sent_once_and_the_edited_note_kept() {
    let mut world = asked("edited", Kind::Fix, "main");
    let body = world.folder.join("body.md");
    std::fs::write(&body, "New words\n").unwrap();
    let edit = Edit {
        title: Some("New title".into()),
        body_file: Some(body.to_string_lossy().into_owned()),
        base: None,
    };
    let mut writes = MockPrWrites::new();
    writes
        .expect_edit()
        .withf(|_, number, edit| *number == 167 && edit.title.as_deref() == Some("New title"))
        .times(1)
        .returning(|_, _, _| Wrote::Done(String::new()));
    let mut reads = MockPrReads::new();
    reads
        .expect_view()
        .returning(|_, _, _| Ok(json!({"body": "New words"})));
    let said = run(&mut world, &edit, &MockBranches::new(), &writes, &reads);
    assert_eq!(said.unwrap(), format!("{KEY} edited\n"));
    assert!(Edited(KEY).is_kept(&world.conn));
}
