use std::path::Path;

use crate::door::{Kept, MoveRow};
use crate::keep::{Keep, Staged};
use crate::store::{open, Db, SqlError};

fn seeded() -> Db {
    let db = open(Path::new(":memory:")).unwrap();
    db.write(|tx| {
        tx.exec(
            "INSERT INTO states (tbl, key, state, version, since, \"by\", why) VALUES
             ('pr', 'shop#1', 'open', 3, 10, 'app', ''), ('item', 'Shop#1/a', 'open', 1, 10, 'app', ''),
             ('item', 'shop#1/b', 'open', 1, 11, 'app', ''), ('item', 'shop#1/c', 'done', 1, 12, 'app', ''),
             ('item', 'shop#12/a', 'open', 1, 13, 'app', '')",
            [],
        )?;
        tx.exec(
            "INSERT INTO moves (tbl, key, event, frm, \"to\", \"by\", at, why, version, refused) VALUES
             ('pr', 'shop#1', 'seen', '', 'draft', 'app', 1, '', 1, 0),
             ('pr', 'shop#1', 'opened', 'draft', 'open', 'app', 2, '', 2, 0),
             ('pr', 'shop#1', 'seen', 'open', 'open', 'app', 3, 'again', 3, 0),
             ('pr', 'shop#1', 'closed', 'open', 'closed', 'app', 4, '', 4, 1),
             ('pr', 'shop#2', 'seen', '', 'draft', 'app', 5, '', 1, 0)",
            [],
        )?;
        tx.exec(
            "INSERT INTO pictures (tbl, key, at, facts) VALUES ('pr', 'shop#1', 7, '{\"key\":\"shop#1\"}')",
            [],
        )?;
        tx.exec(
            "INSERT INTO items (pr, item, kind) VALUES ('shop#1', 'shop#1/b', 'finding'), ('shop#1', 'shop#1/a', 'call')",
            [],
        )?;
        tx.exec(
            "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state, began, event_at) VALUES
             ('fix-a', 'fix', 'fix', 'shop#1', '', '', '', 100, 'ended', 100, 150),
             ('fix-b', 'fix', 'fix', 'shop#1', '', '', '', 200, 'ended', 200, 0),
             ('fix-c', 'fix', 'fix', 'shop#1', '', '', '', 300, 'working', 300, 0)",
            [],
        )?;
        Ok::<(), SqlError>(())
    })
    .unwrap();
    let keep = Keep::on(&db);
    keep.note_put("pass-mark", "shop#1", "{}").unwrap();
    keep.note_put("said", "shop#1/t1", "your call: look")
        .unwrap();
    keep.note_put("said", "shop#1/t2", "fixed").unwrap();
    keep.note_put("said", "shop#10/t1", "fixed").unwrap();
    keep.serve_put("tickets-read-version", "4").unwrap();
    keep.put_switch("shop#1", "auto_fix", true).unwrap();
    keep.put_switch("shop#1", "auto_push", false).unwrap();
    keep.put_names(&[("sam".parse().unwrap(), "Sam Stone".into())], 10)
        .unwrap();
    let staged = Staged {
        folder: "work".into(),
        head: None,
        read: None,
    };
    keep.put_staged("shop#1", &staged, 10).unwrap();
    keep.put_change("shop#1", "asked", 10).unwrap();
    db
}

fn answers(db: &Db) -> Vec<String> {
    let keep = Keep::on(db);
    let kept = |key: &str| {
        Kept::read(db, "pr", key)
            .unwrap()
            .map(|kept| format!("{} {} {}", kept.state, kept.version, kept.since))
    };
    let moved =
        |row: Option<MoveRow>| row.map(|row| format!("{} {} {}", row.id, row.event, row.to));
    let (sam, kim) = ("sam".parse().unwrap(), "kim".parse().unwrap());
    vec![
        format!("{:?}", keep.note_get("pass-mark", "shop#1").unwrap()),
        format!("{:?}", keep.note_get("pass-mark", "shop#2").unwrap()),
        format!("{:?}", keep.notes_under("said", "shop#1/").unwrap()),
        format!("{:?}", keep.notes("said").unwrap()),
        format!("{:?}", keep.serve_get("tickets-read-version").unwrap()),
        format!("{:?}", keep.serve_get("nothing-here").unwrap()),
        format!("{:?} {:?}", kept("shop#1"), kept("shop#2")),
        format!("{:?}", keep.switch("shop#1", "auto_fix").unwrap()),
        format!("{:?}", keep.switch("shop#1", "auto_push").unwrap()),
        format!("{:?}", keep.switch("shop#2", "auto_fix").unwrap()),
        format!(
            "{:?} {:?}",
            keep.name_of(&sam).unwrap(),
            keep.name_of(&kim).unwrap()
        ),
        format!(
            "{:?} {:?}",
            keep.staged("shop#1").unwrap(),
            keep.staged("shop#2").unwrap()
        ),
        format!(
            "{} {}",
            keep.change_open("shop#1").unwrap(),
            keep.change_open("shop#2").unwrap()
        ),
        format!(
            "{:?} {:?}",
            keep.items_of("shop#1").unwrap(),
            keep.items_of("shop#2").unwrap()
        ),
        format!(
            "{} {} {}",
            keep.items_in("shop#1", "open").unwrap(),
            keep.items_in("shop#1", "done").unwrap(),
            keep.items_in("shop#12", "open").unwrap()
        ),
        format!(
            "{:?} {:?}",
            keep.picture("pr", "shop#1").unwrap(),
            keep.picture("pr", "shop#2").unwrap()
        ),
        format!(
            "{:?} {:?}",
            keep.picture_at("pr", "shop#1").unwrap(),
            keep.picture_at("pr", "shop#2").unwrap()
        ),
        format!("{:?}", keep.ended_fixes("shop#1").unwrap()),
        format!("{:?}", moved(MoveRow::last(db, "pr", "shop#1").unwrap())),
        format!(
            "{:?}",
            moved(MoveRow::newest(db, "pr", "shop#1", "seen").unwrap())
        ),
        format!(
            "{:?}",
            moved(MoveRow::newest(db, "pr", "shop#1", "closed").unwrap())
        ),
        format!("{:?}", moved(MoveRow::last(db, "pr", "shop#3").unwrap())),
    ]
}

#[test]
fn reads_in_a_read_step_answer_what_reads_outside_one_answer() {
    let db = seeded();
    let outside = answers(&db);
    let inside = db.read_step(|| answers(&db));
    assert_eq!(inside, outside);
}

#[test]
fn a_note_written_in_a_read_step_is_read_back_in_that_step() {
    let db = seeded();
    let (before, after) = db.read_step(|| {
        let keep = Keep::on(&db);
        let before = keep.note_get("pass-mark", "shop#2").unwrap();
        keep.note_put("pass-mark", "shop#2", "{}").unwrap();
        (before, keep.note_get("pass-mark", "shop#2").unwrap())
    });
    assert_eq!(before, None);
    assert_eq!(after.as_deref(), Some("{}"));
}

#[test]
fn a_switch_turned_in_a_read_step_is_read_back_in_that_step() {
    let db = seeded();
    let after = db.read_step(|| {
        let keep = Keep::on(&db);
        assert_eq!(keep.switch("shop#1", "auto_fix").unwrap(), Some(true));
        keep.put_switch("shop#1", "auto_fix", false).unwrap();
        keep.switch("shop#1", "auto_fix").unwrap()
    });
    assert_eq!(after, Some(false));
}
