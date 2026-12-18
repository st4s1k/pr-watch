use prw_core::githost::MockGitHost;
use prw_core::githost::{Edit, Summary, Wrote};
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

fn run(world: &mut World, edit: &Edit, host: &MockGitHost) -> Result<String, Failure> {
    let caller = Caller::Session("asker".into());
    let nobody = Reviewers::default();
    run_as(world, &caller, (edit, &nobody), host)?.said
}

fn run_as(
    world: &mut World,
    caller: &Caller,
    (edit, reviewers): (&Edit, &Reviewers),
    host: &MockGitHost,
) -> Result<Done, Failure> {
    let state_dir = world.state_dir.clone();
    let pr: PrKey = KEY.parse().unwrap();
    Ask {
        ctx: &mut world.ctx(NOW),
        state_dir: &state_dir,
        pr: &pr,
        caller,
        host,
        git: None,
        resolve_login: false,
    }
    .run(edit, reviewers)
}

fn chat(world: &mut World) -> Caller {
    Caller::Chat(Box::new(
        Chat::open_record(&mut world.conn, &json!({"pr": KEY}), NOW).unwrap(),
    ))
}

fn with_summary(host: &mut MockGitHost, base: &str, logins: &[&str]) {
    let view = Summary {
        base: base.into(),
        requested: logins.iter().map(ToString::to_string).collect(),
        ..Summary::default()
    };
    host.expect_summary()
        .returning(move |_, _| Ok(view.clone()));
}

fn requested(base: &str, logins: &[&str]) -> MockGitHost {
    let mut host = MockGitHost::new();
    with_summary(&mut host, base, logins);
    host
}

fn names(logins: &[&str]) -> Vec<String> {
    logins.iter().map(ToString::to_string).collect()
}

#[test]
fn a_chat_sets_the_base_at_once_with_its_undo() {
    let mut world = World::new("chat-base");
    world.pr(KEY, Pr::Fixing, picture("head"));
    let caller = chat(&mut world);
    let mut host = requested("main", &[]);
    host.expect_set_base()
        .withf(|_, _, base| base == "release")
        .times(1)
        .returning(|_, _, _| Wrote::Done(String::new()));
    let edit = Edit {
        base: Some("release".into()),
        ..Edit::default()
    };
    let done = run_as(&mut world, &caller, (&edit, &Reviewers::default()), &host).unwrap();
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
    let mut host = requested("main", &[]);
    host.expect_edit()
        .returning(|_, _, _| Wrote::Done(String::new()));
    host.expect_request_reviewers()
        .returning(|_, _, _| Wrote::Done(String::new()));
    let edit = Edit {
        title: Some("New title".into()),
        ..Edit::default()
    };
    let reviewers = Reviewers {
        add: names(&["alice"]),
        remove: Vec::new(),
    };
    let (done, lines) = log::captured(|| run_as(&mut world, &caller, (&edit, &reviewers), &host));
    assert_eq!(done.unwrap().changes.len(), 2);
    assert!(lines.is_empty(), "{lines:?}");
}

#[test]
fn a_chat_changes_only_the_reviewers_that_change() {
    let mut world = World::new("chat-reviewers");
    world.pr(KEY, Pr::Fixing, picture("head"));
    let caller = chat(&mut world);
    let mut host = requested("main", &["bob", "carl"]);
    host.expect_request_reviewers()
        .withf(|_, _, logins| logins == ["alice".parse().unwrap()])
        .times(1)
        .returning(|_, _, _| Wrote::Done(String::new()));
    host.expect_remove_reviewers()
        .withf(|_, _, logins| logins == ["bob".parse().unwrap()])
        .times(1)
        .returning(|_, _, _| Wrote::Done(String::new()));
    let reviewers = Reviewers {
        add: names(&["alice", "carl"]),
        remove: names(&["bob", "dave"]),
    };
    let done = run_as(&mut world, &caller, (&Edit::default(), &reviewers), &host).unwrap();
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
        &MockGitHost::new(),
    );
    assert!(why.is_err_and(|why| why.line.contains("never changes reviewers")));
}

#[test]
fn a_base_under_a_merged_pr_is_refused_and_nothing_is_edited() {
    let mut world = asked("under-merged", Kind::Build, "feature/under");
    let mut host = MockGitHost::new();
    host.expect_merged_under()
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
    let why = run(&mut world, &edit, &host);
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
    let mut host = MockGitHost::new();
    host.expect_edit()
        .withf(|_, number, edit| {
            *number == prw_types::PrNumber::new(167) && edit.title.as_deref() == Some("New title")
        })
        .times(1)
        .returning(|_, _, _| Wrote::Done(String::new()));
    host.expect_summary().returning(|_, _| {
        Ok(Summary {
            body: "New words".into(),
            ..Summary::default()
        })
    });
    let said = run(&mut world, &edit, &host);
    assert_eq!(said.unwrap(), format!("{KEY} edited\n"));
    assert!(Edited(KEY).is_kept(&world.conn));
}

#[test]
fn session_pr_allows_own_pr_and_refuses_other_or_unknown_session() {
    let mut world = asked("comment-own", Kind::Fix, "main");
    let state_dir = world.state_dir.clone();
    let own = Caller::Session("asker".into());
    {
        let ctx = world.ctx(NOW);
        let access = SessionPr {
            ctx: &ctx,
            state_dir: &state_dir,
        };
        assert!(access.check(&own, KEY).is_ok());
        let err = access.check(&own, "orders#999").unwrap_err().line;
        assert!(err.contains("orders#999 is not your PR"), "{err}");
        let unknown = Caller::Session("unknown-id".into());
        let err = access.check(&unknown, KEY).unwrap_err().line;
        assert!(err.contains("is not your PR"), "{err}");
        assert!(access.check(&Caller::You, "orders#999").is_ok());
    }
    let chat_caller = chat(&mut world);
    let ctx = world.ctx(NOW);
    let access = SessionPr {
        ctx: &ctx,
        state_dir: &state_dir,
    };
    assert!(access.check(&chat_caller, "orders#999").is_ok());
}

#[test]
fn a_session_edit_with_a_base_changes_the_base_on_github() {
    let mut world = asked("session-base", Kind::Build, "main");
    let mut host = requested("main", &[]);
    host.expect_merged_under().returning(|_, _, _| Ok(None));
    host.expect_edit()
        .withf(|_, number, edit| {
            *number == prw_types::PrNumber::new(167) && edit.base.as_deref() == Some("other")
        })
        .times(1)
        .returning(|_, _, _| Wrote::Done(String::new()));
    let edit = Edit {
        base: Some("other".into()),
        ..Edit::default()
    };
    let said = run(&mut world, &edit, &host).unwrap();
    assert_eq!(said, format!("{KEY} edited\n"));

    let mut chat_world = World::new("chat-title-and-base");
    chat_world.pr(KEY, Pr::Fixing, picture("head"));
    let caller = chat(&mut chat_world);
    let mut host = MockGitHost::new();
    host.expect_edit()
        .withf(|_, _, edit| edit.title.as_deref() == Some("New") && edit.base.is_none())
        .times(1)
        .returning(|_, _, _| Wrote::Done(String::new()));
    host.expect_set_base()
        .withf(|_, _, base| base == "other")
        .times(1)
        .returning(|_, _, _| Wrote::Done(String::new()));
    with_summary(&mut host, "main", &[]);
    let both = Edit {
        title: Some("New".into()),
        base: Some("other".into()),
        ..Edit::default()
    };
    let done = run_as(
        &mut chat_world,
        &caller,
        (&both, &Reviewers::default()),
        &host,
    )
    .unwrap();
    assert_eq!(done.changes.len(), 2);
}

#[test]
fn login_resolution_follows_account_presence() {
    for (name, host_name, resolve_login) in [
        ("predit-no-acc", "predit-no-acc.example.test", false),
        ("predit-with-acc", "predit-with-acc.example.test", true),
    ] {
        let mut world = asked(name, Kind::Build, "main");
        let cfg = serde_json::json!({
            "notifications": false,
            "repos": [{
                "repo": "acme/orders",
                "name": "orders",
                "host": host_name,
                "folder": world.folder
            }]
        });
        std::fs::write(world.state_dir.config(), cfg.to_string()).unwrap();
        let mut host = MockGitHost::new();
        host.expect_edit()
            .times(1)
            .returning(|_, _, _| Wrote::Done(String::new()));
        with_summary(&mut host, "main", &[]);
        if resolve_login {
            host.expect_login()
                .withf(move |h| h == host_name)
                .times(1)
                .returning(|_| Ok("me".parse().unwrap()));
        } else {
            host.expect_login().never();
        }
        let state_dir = world.state_dir.clone();
        let pr: PrKey = KEY.parse().unwrap();
        let edit = Edit {
            title: Some("New".into()),
            ..Edit::default()
        };
        let caller = Caller::Session("asker".into());
        let done = Ask {
            ctx: &mut world.ctx(NOW),
            state_dir: &state_dir,
            pr: &pr,
            caller: &caller,
            host: &host,
            git: None,
            resolve_login,
        }
        .run(&edit, &Reviewers::default())
        .unwrap();
        assert!(done.said.is_ok());
    }
}
