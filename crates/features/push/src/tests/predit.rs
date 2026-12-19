use prw_core::githost::MockGitHost;
use prw_core::githost::{Edit, Summary, Wrote};
use prw_core::session::Kind;
use prw_pr::pr::Pr;
use prw_store::chat::Chat;
use serde_json::json;

use crate::pushworld::{picture, World, KEY, NOW};

use super::*;

fn asked(name: &str, kind: Kind, base: &str) -> World {
    let mut world = World::new(name);
    let mut under = picture("head");
    under.base = base.into();
    world.pr(KEY, Pr::Fixing, under);
    world.session("asker", kind);
    world
}

fn chat(world: &mut World) -> Caller {
    Caller::Chat(Box::new(
        Chat::open_record(&mut world.conn, &json!({"pr": KEY}), NOW).unwrap(),
    ))
}

#[test]
fn edit_shell_sends_edit_and_keeps_edited_note() {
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
    let state_dir = world.state_dir.clone();
    let pr: PrKey = KEY.parse().unwrap();
    let caller = Caller::Session("asker".into());
    let done = Ask {
        ctx: &mut world.ctx(NOW),
        state_dir: &state_dir,
        pr: &pr,
        caller: &caller,
        host: &host,
        git: None,
        resolve_login: false,
    }
    .run(&edit, &Reviewers::default())
    .unwrap();
    assert_eq!(done.said.unwrap(), format!("{KEY} edited\n"));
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
fn local_refusal_does_not_call_host_merged_under() {
    let mut world = asked("no-host-on-local-refusal", Kind::Fix, "main");
    let state_dir = world.state_dir.clone();
    let pr: PrKey = KEY.parse().unwrap();
    let caller = Caller::Session("asker".into());
    let mut host = MockGitHost::new();
    host.expect_merged_under().never();
    let edit = Edit {
        base: Some("other".into()),
        ..Edit::default()
    };
    let why = Ask {
        ctx: &mut world.ctx(NOW),
        state_dir: &state_dir,
        pr: &pr,
        caller: &caller,
        host: &host,
        git: None,
        resolve_login: false,
    }
    .run(&edit, &Reviewers::default())
    .err()
    .unwrap();
    assert!(why.line.contains("never sets the base"), "{}", why.line);
}
