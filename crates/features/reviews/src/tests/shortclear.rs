use super::*;
use crate::sessionworld::{World, KEY};
use prw_core::githost::MockGitHost;
use prw_core::githost::{Why, Wrote};
use prw_pr::picture::{Checks, MainDiff, Picture};

const KEPT: &str = r#"{"id":"7001","run":1}"#;

fn world(name: &str, kind: &str) -> World {
    let mut world = World::new(name);
    world.watched();
    keep::Keep::on(&world.conn)
        .note_put(COMMENT, &format!("{kind}/{KEY}"), KEPT)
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

fn checks(failing: u32, pending: u32) -> Picture {
    Picture {
        main_diff: MainDiff {
            conflicts: true,
            ..MainDiff::default()
        },
        checks: Checks {
            failing,
            pending,
            total: 1,
            ..Checks::default()
        },
        ..Picture::default()
    }
}

fn clear(world: &mut World, writes: &MockGitHost) {
    world.ctx(|state_dir, _, _, ctx| Clear::of(Some(writes)).run(ctx, state_dir).unwrap());
}

fn kept(world: &World, kind: &str) -> Option<String> {
    keep::Keep::on(&world.conn)
        .note_get(COMMENT, &format!("{kind}/{KEY}"))
        .unwrap()
}

fn refused() -> Wrote {
    Wrote::Refused(Why("HTTP 403 Forbidden".into()))
}

fn deleted(writes: &mut MockGitHost, answer: fn() -> Wrote) {
    writes
        .expect_delete_comment()
        .withf(|repo, id| repo.name.as_str() == "orders" && id == "7001")
        .times(1)
        .returning(move |_, _| answer());
}

#[test]
fn the_conflict_comment_goes_once_the_conflict_is_gone_and_stays_while_it_holds() {
    let mut world = world("clear-conflict", "conflict");
    shown(
        &world,
        Picture {
            main_diff: MainDiff {
                conflicts: true,
                ..MainDiff::default()
            },
            ..Picture::default()
        },
    );
    clear(&mut world, &MockGitHost::new());
    assert!(kept(&world, "conflict").is_some());

    shown(&world, Picture::default());
    let mut writes = MockGitHost::new();
    deleted(&mut writes, || Wrote::Done(String::new()));
    clear(&mut world, &writes);
    assert_eq!(kept(&world, "conflict"), None);
}

#[test]
fn the_failing_checks_comment_goes_once_the_checks_are_green_and_stays_while_one_fails_or_runs() {
    let mut world = world("clear-checks", "checks");
    for (failing, pending) in [(0, 1), (1, 0)] {
        shown(&world, checks(failing, pending));
        clear(&mut world, &MockGitHost::new());
    }
    assert!(kept(&world, "checks").is_some());

    shown(&world, checks(0, 0));
    let mut writes = MockGitHost::new();
    deleted(&mut writes, || Wrote::Done(String::new()));
    clear(&mut world, &writes);
    assert_eq!(kept(&world, "checks"), None);
}

#[test]
fn a_refused_delete_edits_the_comment_to_the_out_of_date_line() {
    let mut world = world("clear-edit", "checks");
    shown(&world, checks(0, 0));
    let mut writes = MockGitHost::new();
    deleted(&mut writes, refused);
    writes
        .expect_edit_comment()
        .withf(|_, id, body| {
            id == "7001"
                && body
                    == "<!-- pr-watch:out-of-date -->\nOut of date: the checks pass at `abc1230`"
        })
        .times(1)
        .returning(|_, _, _| Wrote::Done(String::new()));
    clear(&mut world, &writes);
    assert_eq!(kept(&world, "checks"), None);
    assert!(prw_errors::Record::list(&world.conn, true)
        .unwrap()
        .is_empty());
    clear(&mut world, &MockGitHost::new());
}

#[test]
fn a_refused_delete_and_a_refused_edit_make_one_errors_record_not_one_per_check() {
    let mut world = world("clear-refused", "checks");
    shown(&world, checks(0, 0));
    let mut writes = MockGitHost::new();
    writes
        .expect_delete_comment()
        .times(2)
        .returning(|_, _| refused());
    writes
        .expect_edit_comment()
        .times(2)
        .returning(|_, _, _| refused());
    clear(&mut world, &writes);
    clear(&mut world, &writes);
    let records = prw_errors::Record::list(&world.conn, true).unwrap();
    assert_eq!(records.len(), 1);
    let text = records[0].json().to_string();
    assert!(
        text.contains("403") && text.contains("issuecomment-7001") && text.contains("orders"),
        "{text}"
    );
    assert!(kept(&world, "checks").is_some());
}

#[test]
fn a_404_on_the_fallback_edit_treats_the_comment_as_already_gone() {
    let mut world = world("clear-edit-404", "conflict");
    shown(&world, Picture::default());
    let mut writes = MockGitHost::new();
    deleted(&mut writes, || {
        Wrote::Unsure(Why("gh did not answer in time".into()))
    });
    writes
        .expect_edit_comment()
        .withf(|_, id, _| id == "7001")
        .times(1)
        .returning(|_, _, _| Wrote::Refused(Why("Not Found (HTTP 404)".into())));
    clear(&mut world, &writes);
    assert_eq!(kept(&world, "conflict"), None);
    assert!(prw_errors::Record::list(&world.conn, true)
        .unwrap()
        .is_empty());
    clear(&mut world, &MockGitHost::new());
}

#[test]
fn a_cached_hide_refused_reports_once_until_the_picture_is_refreshed() {
    let mut world = world("clear-hide-refused", "conflict");
    shown(
        &world,
        Picture {
            mine: true,
            hide_refused: vec!["TLS handshake timeout".into()],
            ..Picture::default()
        },
    );
    clear(&mut world, &MockGitHost::new());
    clear(&mut world, &MockGitHost::new());
    let records = prw_errors::Record::list(&world.conn, true).unwrap();
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].count, 1);

    world
        .conn
        .write(|tx| {
            tx.exec(
                "UPDATE pictures SET at = at + 1 WHERE tbl = 'pr' AND key = ?1",
                [KEY],
            )
        })
        .unwrap();
    clear(&mut world, &MockGitHost::new());
    let records = prw_errors::Record::list(&world.conn, true).unwrap();
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].count, 2);
}
