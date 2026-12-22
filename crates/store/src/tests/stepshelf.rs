use std::cell::Cell;
use std::path::Path;

use prw_types::loads::{Load, Loads};
use rusqlite::trace::{TraceEvent, TraceEventCodes};

use crate::door::{Kept, MoveRow};
use crate::keep::{Keep, Staged, NOTES_UNDER};
use crate::store::{open, Db, SqlError};

thread_local!(static NOTE_TABLE_LOADS: Cell<usize> = const { Cell::new(0) });

fn in_a_step_of<T>(db: &mut Db, work: impl FnOnce(&Db) -> T) -> T {
    Db::read_step_in(db, |db| db, |db| work(db))
}

fn statements_of(work: impl FnOnce()) -> usize {
    Loads::reset();
    work();
    Loads::count(Load::Statements)
}

fn count_note_table_loads(db: &mut Db) {
    NOTE_TABLE_LOADS.set(0);
    db.raw_mut()
        .trace_v2(
            TraceEventCodes::SQLITE_TRACE_STMT,
            Some(|event: TraceEvent<'_>| {
                if matches!(event, TraceEvent::Stmt(_, sql) if sql == NOTES_UNDER) {
                    NOTE_TABLE_LOADS.set(NOTE_TABLE_LOADS.get() + 1);
                }
            }),
        )
        .unwrap();
}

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
fn reads_in_a_step_of_a_check_answer_what_reads_outside_one_answer() {
    let mut db = seeded();
    let outside = answers(&db);
    let inside = in_a_step_of(&mut db, answers);
    assert_eq!(inside, outside);
}

#[test]
fn twenty_notes_read_in_a_step_of_a_check_run_one_statement() {
    let mut db = seeded();
    let statements = in_a_step_of(&mut db, |db| {
        let keep = Keep::on(db);
        keep.name_of(&"sam".parse().unwrap()).unwrap();
        statements_of(|| {
            for number in 0..20 {
                keep.note_get("pass-mark", &format!("shop#{number}"))
                    .unwrap();
            }
        })
    });
    assert_eq!(statements, 1);
}

#[test]
fn a_step_that_writes_after_each_read_loads_the_table_at_most_five_times() {
    let mut db = seeded();
    count_note_table_loads(&mut db);
    in_a_step_of(&mut db, |db| {
        let keep = Keep::on(db);
        for turn in 0..50 {
            let written = turn.to_string();
            keep.note_put("pass-mark", "shop#1", &written).unwrap();
            assert_eq!(keep.note_get("pass-mark", "shop#1").unwrap(), Some(written));
        }
    });
    let loads = NOTE_TABLE_LOADS.get();
    assert!((1..=5).contains(&loads), "{loads} loads");
}

#[test]
fn a_step_after_one_that_wrote_often_keeps_its_tables_again() {
    let mut db = seeded();
    in_a_step_of(&mut db, |db| {
        let keep = Keep::on(db);
        for turn in 0..50 {
            keep.note_get("pass-mark", "shop#1").unwrap();
            keep.note_put("pass-mark", "shop#1", &turn.to_string())
                .unwrap();
        }
    });
    count_note_table_loads(&mut db);
    in_a_step_of(&mut db, |db| {
        let keep = Keep::on(db);
        assert_eq!(
            keep.note_get("pass-mark", "shop#1").unwrap().as_deref(),
            Some("49")
        );
    });
    assert_eq!(NOTE_TABLE_LOADS.get(), 1);
}

#[test]
fn a_read_step_that_ends_inside_a_step_of_a_check_leaves_the_loaded_tables() {
    let mut db = seeded();
    let statements = in_a_step_of(&mut db, |db| {
        let keep = Keep::on(db);
        keep.note_get("pass-mark", "shop#1").unwrap();
        db.read_step(|| keep.note_get("pass-mark", "shop#2").unwrap());
        statements_of(|| {
            keep.note_get("pass-mark", "shop#3").unwrap();
        })
    });
    assert_eq!(statements, 0);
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

fn noted(notes: &[(&str, usize)]) -> Db {
    let db = open(Path::new(":memory:")).unwrap();
    let keep = Keep::on(&db);
    for (kind, count) in notes {
        for number in 1..=*count {
            keep.note_put(kind, &format!("shop#{number}"), &format!("{kind} {number}"))
                .unwrap();
        }
    }
    db
}

fn shelved_by<T>(db: &Db, reads: impl FnOnce(&Keep<'_>) -> T) -> (T, usize) {
    Loads::reset();
    let answer = db.read_step(|| reads(&Keep::on(db)));
    (answer, Loads::count(Load::ShelvedNote))
}

#[test]
fn a_note_read_in_a_read_step_loads_only_the_notes_of_its_kind() {
    let db = noted(&[("pass-mark", 3), ("watchlog", 200)]);
    let (found, loaded) = shelved_by(&db, |keep| keep.note_get("pass-mark", "shop#2").unwrap());
    assert_eq!(found.as_deref(), Some("pass-mark 2"));
    assert_eq!(loaded, 3);
}

#[test]
fn a_kind_whose_name_starts_another_kinds_name_answers_only_its_own_notes() {
    let kinds = ["review-run", "review-runs", "pass-ended", "pass-ended-at"];
    let db = noted(&kinds.map(|kind| (kind, 2)));
    db.read_step(|| {
        let keep = Keep::on(&db);
        for kind in kinds {
            let own = |number: usize| (format!("shop#{number}"), format!("{kind} {number}"));
            assert_eq!(
                keep.note_get(kind, "shop#1").unwrap(),
                Some(format!("{kind} 1"))
            );
            assert_eq!(keep.notes(kind).unwrap(), [own(1), own(2)]);
            assert_eq!(keep.notes_under(kind, "shop#2").unwrap(), [own(2)]);
        }
    });
}

#[test]
fn the_heavy_kinds_are_read_one_by_one_and_never_go_on_the_shelf() {
    for kind in ["review-run", "review-plan", "refs-session"] {
        let db = noted(&[(kind, 5)]);
        let (found, loaded) = shelved_by(&db, |keep| {
            (1..=5)
                .map(|number| keep.note_get(kind, &format!("shop#{number}")).unwrap())
                .collect::<Vec<_>>()
        });
        let own: Vec<_> = (1..=5)
            .map(|number| Some(format!("{kind} {number}")))
            .collect();
        assert_eq!(found, own);
        assert_eq!(loaded, 0, "{kind}");
        let (listed, loaded) = shelved_by(&db, |keep| keep.notes(kind).unwrap().len());
        assert_eq!((listed, loaded), (5, 0), "{kind}");
    }
}
