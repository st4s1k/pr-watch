use prw_core::branches::MockBranches;
use prw_core::githost::MockGitHost;
use prw_core::githost::{Edit, Summary, Wrote};
use prw_core::prwrites::MockPrWrites;
use prw_pr::picture::Picture;
use prw_pr::pr::Pr;
use prw_store::chat::Chat;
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
    reads: &MockGitHost,
) -> Result<String, Failure> {
    let caller = Caller::Session("asker".into());
    let nobody = Reviewers::default();
    run_as(world, &caller, (edit, &nobody), branches, writes, reads)?.said
}

fn run_as(
    world: &mut World,
    caller: &Caller,
    (edit, reviewers): (&Edit, &Reviewers),
    branches: &MockBranches,
    writes: &MockPrWrites,
    reads: &MockGitHost,
) -> Result<Done, Failure> {
    let state_dir = world.state_dir.clone();
    let pr: PrKey = KEY.parse().unwrap();
    Ask {
        ctx: &mut world.ctx(NOW),
        state_dir: &state_dir,
        pr: &pr,
        caller,
        branches,
        writes,
        reads,
        git: None,
        account: None,
    }
    .run(edit, reviewers)
}

fn chat(world: &mut World) -> Caller {
    Caller::Chat(Box::new(
        Chat::open_record(&mut world.conn, &json!({"pr": KEY}), NOW).unwrap(),
    ))
}

fn requested(base: &str, logins: &[&str]) -> MockGitHost {
    let view = Summary {
        base: base.into(),
        requested: logins.iter().map(ToString::to_string).collect(),
        ..Summary::default()
    };
    let mut reads = MockGitHost::new();
    reads
        .expect_summary()
        .returning(move |_, _| Ok(view.clone()));
    reads
}

fn names(logins: &[&str]) -> Vec<String> {
    logins.iter().map(ToString::to_string).collect()
}

#[test]
fn a_chat_sets_the_base_at_once_with_its_undo() {
    let mut world = World::new("chat-base");
    world.pr(KEY, Pr::Fixing, picture("head"));
    let caller = chat(&mut world);
    let mut writes = MockPrWrites::new();
    writes
        .expect_set_base()
        .withf(|_, _, base| base == "release")
        .times(1)
        .returning(|_, _, _| Wrote::Done(String::new()));
    let edit = Edit {
        base: Some("release".into()),
        ..Edit::default()
    };
    let done = run_as(
        &mut world,
        &caller,
        (&edit, &Reviewers::default()),
        &MockBranches::new(),
        &writes,
        &requested("main", &[]),
    )
    .unwrap();
    assert_eq!(
        done.changes,
        [Changed {
            text: format!("Base of {KEY}: main → release"),
            undo: Some(format!("pr-edit {KEY} --base main")),
        }]
    );
}

#[test]
fn a_chats_edit_leaves_its_activity_line_to_the_change_alone() {
    let mut world = World::new("chat-one-line");
    world.pr(KEY, Pr::Fixing, picture("head"));
    let caller = chat(&mut world);
    let mut writes = MockPrWrites::new();
    writes
        .expect_edit()
        .returning(|_, _, _| Wrote::Done(String::new()));
    writes
        .expect_request_reviewers()
        .returning(|_, _, _| Wrote::Done(String::new()));
    let edit = Edit {
        title: Some("New title".into()),
        ..Edit::default()
    };
    let reviewers = Reviewers {
        add: names(&["alice"]),
        remove: Vec::new(),
    };
    let (done, lines) = log::captured(|| {
        run_as(
            &mut world,
            &caller,
            (&edit, &reviewers),
            &MockBranches::new(),
            &writes,
            &requested("main", &[]),
        )
    });
    assert_eq!(done.unwrap().changes.len(), 2);
    assert!(lines.is_empty(), "{lines:?}");
}

#[test]
fn a_chat_changes_only_the_reviewers_that_change() {
    let mut world = World::new("chat-reviewers");
    world.pr(KEY, Pr::Fixing, picture("head"));
    let caller = chat(&mut world);
    let mut writes = MockPrWrites::new();
    writes
        .expect_request_reviewers()
        .withf(|_, _, logins| logins == ["alice".parse().unwrap()])
        .times(1)
        .returning(|_, _, _| Wrote::Done(String::new()));
    writes
        .expect_remove_reviewers()
        .withf(|_, _, logins| logins == ["bob".parse().unwrap()])
        .times(1)
        .returning(|_, _, _| Wrote::Done(String::new()));
    let reviewers = Reviewers {
        add: names(&["alice", "carl"]),
        remove: names(&["bob", "dave"]),
    };
    let done = run_as(
        &mut world,
        &caller,
        (&Edit::default(), &reviewers),
        &MockBranches::new(),
        &writes,
        &requested("main", &["bob", "carl"]),
    )
    .unwrap();
    assert_eq!(
        done.changes,
        [Changed {
            text: format!("Reviewers of {KEY}: + alice, − bob"),
            undo: Some(format!(
                "pr-edit {KEY} --add-reviewer bob --remove-reviewer alice"
            )),
        }]
    );
}

#[test]
fn a_base_the_pr_has_already_writes_nothing() {
    let mut world = World::new("chat-same-base");
    world.pr(KEY, Pr::Fixing, picture("head"));
    let caller = chat(&mut world);
    let edit = Edit {
        base: Some("main".into()),
        ..Edit::default()
    };
    let done = run_as(
        &mut world,
        &caller,
        (&edit, &Reviewers::default()),
        &MockBranches::new(),
        &MockPrWrites::new(),
        &requested("main", &[]),
    )
    .unwrap();
    assert!(done.changes.is_empty(), "{:?}", done.changes);
}

#[test]
fn a_work_session_changes_no_reviewer() {
    let mut world = asked("no-reviewers", Kind::Build, "main");
    let reviewers = Reviewers {
        add: names(&["alice"]),
        remove: Vec::new(),
    };
    let why = run_as(
        &mut world,
        &Caller::Session("asker".into()),
        (&Edit::default(), &reviewers),
        &MockBranches::new(),
        &MockPrWrites::new(),
        &MockGitHost::new(),
    );
    assert!(why.is_err_and(|why| why.line.contains("never changes reviewers")));
}

#[test]
fn a_base_under_a_merged_pr_is_refused_and_nothing_is_edited() {
    let mut world = asked("under-merged", Kind::Build, "feature/under");
    let mut branches = MockBranches::new();
    branches
        .expect_merged_under()
        .withf(|_, branch, default| branch == "feature/under" && default == "main")
        .returning(|_, _, _| {
            Ok(Some((
                prw_types::PrNumber::new(12),
                "abcdef0".parse().unwrap(),
            )))
        });
    let edit = Edit {
        base: Some("main".into()),
        ..Edit::default()
    };
    let (writes, reads) = (MockPrWrites::new(), MockGitHost::new());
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
        .withf(|_, number, edit| {
            *number == prw_types::PrNumber::new(167) && edit.title.as_deref() == Some("New title")
        })
        .times(1)
        .returning(|_, _, _| Wrote::Done(String::new()));
    let mut reads = MockGitHost::new();
    reads.expect_summary().returning(|_, _| {
        Ok(Summary {
            body: "New words".into(),
            ..Summary::default()
        })
    });
    let said = run(&mut world, &edit, &MockBranches::new(), &writes, &reads);
    assert_eq!(said.unwrap(), format!("{KEY} edited\n"));
    assert!(Edited(KEY).is_kept(&world.conn));
}
