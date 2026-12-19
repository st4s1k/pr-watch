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
    let mut writes = MockGitHost::new();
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
        .note_get(COMMENT, &format!("checks/{KEY}"))
        .unwrap()
        .is_some());

    world.ctx(|state_dir, _, _, ctx| Clear::of(Some(&writes)).run(ctx, state_dir).unwrap());
    assert_eq!(
        keep::Keep::on(&world.conn)
            .note_get(COMMENT, &format!("checks/{KEY}"))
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
