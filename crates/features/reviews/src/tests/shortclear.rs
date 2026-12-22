use super::*;
use crate::sessionworld::{Mocks, World, KEY, NOW, RENAMED};
use crate::short::{CHECKS, CONFLICT};
use prw_core::githost::MockGitHost;
use prw_core::githost::{Why, Wrote};
use prw_pr::picture::{Checks, MainDiff, Picture};
use prw_store::testhelp::TestDb;

fn writes_host() -> MockGitHost {
    MockGitHost::new()
}

const KEPT: &str = r#"{"id":"7001","run":1}"#;

fn unnoted(name: &str) -> World {
    let mut world = World::new(name);
    world.watched();
    world
}

fn world(name: &str, kind: &str) -> World {
    let world = unnoted(name);
    keep::Keep::on(&world.conn)
        .note_put(LOOK_COMMENT, &format!("{KEY}/{kind}"), KEPT)
        .unwrap();
    world
}

fn shown(world: &World, picture: Picture) {
    world.picture(&Picture {
        key: KEY.into(),
        head: "abc1230".parse().ok(),
        ..picture
    });
}

fn refused() -> Wrote {
    Wrote::Refused(Why("HTTP 403 Forbidden".into()))
}

#[test]
fn shortclear_shell_takes_down_falls_back_to_edit_and_deduplicates_reports() {
    let mut world = world("clear-edit", "checks");
    shown(
        &world,
        Picture {
            main_diff: MainDiff {
                conflicts: true,
                ..MainDiff::default()
            },
            checks: Checks {
                failing: 0,
                pending: 0,
                total: 1,
                ..Checks::default()
            },
            ..Picture::default()
        },
    );
    let mut writes = writes_host();
    writes
        .expect_delete_comment()
        .withf(|repo, id| repo.name.as_str() == "orders" && id == "7001")
        .times(3)
        .returning(|_, _| refused());
    let mut seq = mockall::Sequence::new();
    writes
        .expect_edit_comment()
        .times(2)
        .in_sequence(&mut seq)
        .returning(|_, _, _| refused());
    writes
        .expect_edit_comment()
        .withf(|_, id, body| {
            id == "7001"
                && body
                    == "<!-- pr-watch:out-of-date -->\nOut of date: the checks pass at `abc1230`"
        })
        .times(1)
        .in_sequence(&mut seq)
        .returning(|_, _, _| Wrote::Done(String::new()));

    for _ in 0..2 {
        world.ctx(|state_dir, _, _, ctx| Clear::of(Some(&writes)).run(ctx, state_dir).unwrap());
    }
    let records = prw_errors::Record::list(&world.conn, true).unwrap();
    assert_eq!(records.len(), 1);
    assert!(keep::Keep::on(&world.conn)
        .note_get(LOOK_COMMENT, &format!("{KEY}/checks"))
        .unwrap()
        .is_some());

    world.ctx(|state_dir, _, _, ctx| Clear::of(Some(&writes)).run(ctx, state_dir).unwrap());
    assert_eq!(
        keep::Keep::on(&world.conn)
            .note_get(LOOK_COMMENT, &format!("{KEY}/checks"))
            .unwrap(),
        None
    );

    shown(
        &world,
        Picture {
            mine: true,
            hide_refused: vec!["TLS handshake timeout".into()],
            ..Picture::default()
        },
    );
    for _ in 0..2 {
        world.ctx(|state_dir, _, _, ctx| Clear::of(None).run(ctx, state_dir).unwrap());
    }
    let records = prw_errors::Record::list(&world.conn, true).unwrap();
    assert!(records.iter().any(|r| r.count == 1));
}

const OTHER: &str = "orders#302";

fn with_old_comments(name: &str) -> World {
    let mut world = world(name, "checks");
    keep::Keep::on(&world.conn)
        .note_put(
            LOOK_COMMENT,
            &format!("{OTHER}/checks"),
            r#"{"id":"7002","run":1}"#,
        )
        .unwrap();
    for key in [KEY, OTHER] {
        world.picture(&Picture {
            key: key.into(),
            head: "abc1230".parse().ok(),
            checks: Checks {
                total: 1,
                ..Checks::default()
            },
            ..Picture::default()
        });
    }
    world.opened();
    world
}

fn run_that_takes_down_only(
    world: &mut World,
    comment: &'static str,
) -> (Result<(), Failure>, Vec<String>) {
    let mut mocks = Mocks::default();
    mocks
        .host
        .expect_delete_comment()
        .withf(move |_, id| id == comment)
        .times(1)
        .returning(|_, _| Wrote::Done(String::new()));
    log::captured(|| {
        world.ctx(|state_dir, _, _, ctx| Clear::of(Some(&mocks.host)).run(ctx, state_dir))
    })
}

#[test]
fn the_comment_on_a_check_that_turns_green_goes_after_its_repo_got_a_new_short_name() {
    let mut world = world("clear-renamed", "checks");
    world.opened();
    world.repo_gets_a_new_short_name();
    world.picture(&Picture {
        key: RENAMED.into(),
        head: "abc1230".parse().ok(),
        checks: Checks {
            total: 1,
            ..Checks::default()
        },
        ..Picture::default()
    });

    let (done, _) = run_that_takes_down_only(&mut world, "7001");

    assert_eq!(done, Ok(()));
    let left = keep::Keep::on(&world.conn).notes(LOOK_COMMENT).unwrap();
    assert_eq!(left, []);
}

#[test]
fn a_pr_with_damaged_facts_does_not_keep_the_old_comment_of_the_next_pr() {
    let mut world = with_old_comments("clear-damaged");
    world.pr_unread("UPDATE pictures SET facts = '{' WHERE tbl = 'pr' AND key = ?1");
    let (done, said) = run_that_takes_down_only(&mut world, "7002");

    assert_eq!(done, Ok(()));
    let line = format!("{KEY}: its old notes were not looked at: ");
    assert_eq!(said.len(), 2, "{said:?}");
    assert!(said[1].starts_with(&line), "{said:?}");
}

#[test]
fn a_database_that_refuses_ends_the_look_at_old_comments_at_the_first_pr() {
    let mut world = with_old_comments("clear-refused");
    TestDb::refuse_deletes_of(
        &world.state_dir().db(),
        "serve",
        &format!("%{KEY}/checks"),
        "refused",
    )
    .unwrap();
    let (done, said) = run_that_takes_down_only(&mut world, "7001");

    assert!(done.is_err_and(|why| why.store));
    assert_eq!(said, Vec::<String>::new());
}

const READ_AT: i64 = NOW - 600;

fn on_the_pr(id: &str, kind: &Kind) -> (String, String) {
    (id.into(), kind.marker.into())
}

fn read_with(world: &World, kept_comments: Vec<(String, String)>, picture: Picture) {
    let read = Picture {
        key: KEY.into(),
        head: "abc1230".parse().ok(),
        kept_comments,
        ..picture
    };
    keep::Keep::on(&world.conn)
        .put_picture(PR, KEY, READ_AT, &serde_json::to_string(&read).unwrap())
        .unwrap();
}

fn closed() -> Picture {
    Picture {
        closed: true,
        ..Picture::default()
    }
}

fn deletes_once(writes: &mut MockGitHost, comment: &'static str, answer: fn() -> Wrote) {
    writes
        .expect_delete_comment()
        .withf(move |_, id| id == comment)
        .times(1)
        .returning(move |_, _| answer());
}

fn done() -> Wrote {
    Wrote::Done(String::new())
}

fn checked_twice(world: &mut World, writes: &MockGitHost) {
    for _ in 0..2 {
        world.ctx(|state_dir, _, _, ctx| Clear::of(Some(writes)).run(ctx, state_dir).unwrap());
    }
}

fn still_on_the_pr(world: &World) -> Vec<(String, String)> {
    Picture::kept(&world.conn, KEY).unwrap().kept_comments
}

#[test]
fn a_comment_taken_down_is_asked_once_and_the_read_time_stays() {
    let merged = Picture {
        merged: true,
        ..Picture::default()
    };
    let open_and_green = Picture {
        checks: Checks {
            total: 1,
            ..Checks::default()
        },
        ..Picture::default()
    };
    for (name, picture) in [
        ("clear-closed", closed()),
        ("clear-merged", merged),
        ("clear-green", open_and_green),
    ] {
        let mut world = unnoted(name);
        read_with(&world, vec![on_the_pr("7001", &CHECKS)], picture);
        let mut writes = writes_host();
        deletes_once(&mut writes, "7001", done);

        checked_twice(&mut world, &writes);

        assert_eq!(still_on_the_pr(&world), [], "{name}");
        assert_eq!(
            keep::Keep::on(&world.conn).picture_at(PR, KEY).unwrap(),
            Some(READ_AT),
            "{name}"
        );
    }
}

#[test]
fn a_comment_named_by_the_note_and_the_picture_is_deleted_once() {
    let mut world = world("clear-both", "checks");
    read_with(&world, vec![on_the_pr("7001", &CHECKS)], closed());
    let mut writes = writes_host();
    deletes_once(&mut writes, "7001", done);

    checked_twice(&mut world, &writes);

    assert_eq!(still_on_the_pr(&world), []);
    assert_eq!(
        keep::Keep::on(&world.conn)
            .note_get(LOOK_COMMENT, &format!("{KEY}/checks"))
            .unwrap(),
        None
    );
}

#[test]
fn only_the_comment_that_could_not_be_taken_down_is_tried_again() {
    let mut world = unnoted("clear-again");
    let stuck = on_the_pr("7001", &CHECKS);
    read_with(
        &world,
        vec![stuck.clone(), on_the_pr("7002", &CHECKS)],
        closed(),
    );
    let mut writes = writes_host();
    writes
        .expect_delete_comment()
        .withf(|_, id| id == "7001")
        .times(2)
        .returning(|_, _| refused());
    writes
        .expect_edit_comment()
        .withf(|_, id, _| id == "7001")
        .times(2)
        .returning(|_, _, _| refused());
    deletes_once(&mut writes, "7002", done);

    checked_twice(&mut world, &writes);

    assert_eq!(still_on_the_pr(&world), [stuck]);
}

#[test]
fn a_comment_edited_to_out_of_date_is_not_edited_again() {
    let mut world = unnoted("clear-edited");
    read_with(&world, vec![on_the_pr("7001", &CHECKS)], closed());
    let mut writes = writes_host();
    deletes_once(&mut writes, "7001", refused);
    writes
        .expect_edit_comment()
        .withf(|_, id, _| id == "7001")
        .times(1)
        .returning(|_, _, _| done());

    checked_twice(&mut world, &writes);

    assert_eq!(still_on_the_pr(&world), []);
}

#[test]
fn both_kinds_of_comment_on_a_closed_pr_are_taken_down_once_each() {
    let mut world = unnoted("clear-kinds");
    read_with(
        &world,
        vec![on_the_pr("7001", &CHECKS), on_the_pr("7002", &CONFLICT)],
        closed(),
    );
    let mut writes = writes_host();
    deletes_once(&mut writes, "7001", done);
    deletes_once(&mut writes, "7002", done);

    checked_twice(&mut world, &writes);

    assert_eq!(still_on_the_pr(&world), []);
}
