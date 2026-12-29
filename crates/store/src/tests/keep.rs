use super::*;
use crate::store;
use std::path::Path;

fn session(conn: &store::Db, kind: &str, key: &str, pr: &str, began: i64) {
    conn.write(|tx| {
        tx.exec(
            "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state, began)
             VALUES (?1, ?2, ?3, ?4, 'j', 'h', '', 1, 'ended', ?5)",
            store::params![format!("{kind}-{key}-{pr}-{began}"), kind, key, pr, began],
        )
    })
    .unwrap();
}

#[test]
fn session_began_needs_a_row_since_the_card_entered() {
    let conn = store::open(Path::new(":memory:")).unwrap();
    let keep = Keep::on(&conn);
    assert!(!keep.session_began("fix", "T-1", "o#1", 100).unwrap());
    session(&conn, "fix", "T-1", "o#1", 99);
    assert!(!keep.session_began("fix", "T-1", "o#1", 100).unwrap());
    session(&conn, "fix", "T-1", "o#2", 100);
    assert!(!keep.session_began("fix", "T-1", "o#1", 100).unwrap());
    session(&conn, "fix", "T-1", "o#1", 100);
    assert!(keep.session_began("fix", "T-1", "o#1", 100).unwrap());
}

#[test]
fn session_began_for_a_build_matches_the_ticket_since_the_card_entered() {
    let conn = store::open(Path::new(":memory:")).unwrap();
    let keep = Keep::on(&conn);
    session(&conn, "build", "T-1", "", 1);
    assert!(!keep.session_began("build", "T-1", "o#1", 100).unwrap());
    session(&conn, "build", "T-1", "", 100);
    assert!(keep.session_began("build", "T-1", "o#1", 100).unwrap());
    assert!(!keep.session_began("build", "T-2", "o#1", 100).unwrap());
    assert!(!keep.session_began("build", "", "o#1", 100).unwrap());
}

#[test]
fn staged_rows_roundtrip_commit_shas_and_empty_read_falls_back_to_head() {
    let conn = store::open(Path::new(":memory:")).unwrap();
    let keep = Keep::on(&conn);
    conn.write(|tx| {
        tx.exec(
            "INSERT INTO staged (key, folder, head, read, at) VALUES ('o#1', '/w1', '', '', 1)",
            [],
        )?;
        tx.exec(
            "INSERT INTO staged (key, folder, head, read, at) VALUES ('o#2', '/w2', 'aaaa111', '', 2)",
            [],
        )?;
        tx.exec(
            "INSERT INTO staged (key, folder, head, read, at) VALUES ('o#3', '/w3', 'aaaa111', 'bbbb222', 3)",
            [],
        )
    })
    .unwrap();
    let s1 = keep.staged("o#1").unwrap().unwrap();
    assert_eq!((&s1.head, &s1.read), (&None, &None));
    let s2 = keep.staged("o#2").unwrap().unwrap();
    let aaaa: prw_types::CommitSha = "aaaa111".parse().unwrap();
    let bbbb: prw_types::CommitSha = "bbbb222".parse().unwrap();
    assert_eq!(
        (s2.head.as_ref(), s2.read.as_ref()),
        (Some(&aaaa), Some(&aaaa))
    );
    let s3 = keep.staged("o#3").unwrap().unwrap();
    assert_eq!(
        (s3.head.as_ref(), s3.read.as_ref()),
        (Some(&aaaa), Some(&bbbb))
    );
    keep.put_staged(
        "o#4",
        &Staged {
            folder: "/w4".into(),
            head: None,
            read: Some(bbbb.clone()),
        },
        4,
    )
    .unwrap();
    let s4 = keep.staged("o#4").unwrap().unwrap();
    assert_eq!((&s4.head, s4.read.as_ref()), (&None, Some(&bbbb)));
}

#[test]
fn names_table_roundtrips_git_logins() {
    let conn = store::open(Path::new(":memory:")).unwrap();
    conn.write(|tx| {
        tx.exec(
            "INSERT INTO names (login, name, at) VALUES ('ann-dev', 'Ann Dev', 100)",
            [],
        )
    })
    .unwrap();
    let keep = Keep::on(&conn);
    let ann: prw_types::gitlogin::GitLogin = "ann-dev".parse().unwrap();
    let bob: prw_types::gitlogin::GitLogin = "bob[bot]".parse().unwrap();
    assert_eq!(keep.name_of(&ann).unwrap().as_deref(), Some("Ann Dev"));
    let kept = keep
        .put_names(
            &[
                (ann.clone(), "Ann Updated".into()),
                (bob.clone(), "Bob Bot".into()),
            ],
            200,
        )
        .unwrap();
    assert_eq!(kept, 2);
    assert_eq!(keep.name_of(&ann).unwrap().as_deref(), Some("Ann Updated"));
    assert_eq!(keep.name_of(&bob).unwrap().as_deref(), Some("Bob Bot"));
}

fn noted() -> store::Db {
    let conn = store::open(Path::new(":memory:")).unwrap();
    let keep = Keep::on(&conn);
    for other in 0..500 {
        keep.note_put("did", &format!("s{other}/1"), "x").unwrap();
    }
    for (key, value) in [("o#1 a", "1"), ("o#1 b", "2"), ("o#10 a", "3")] {
        keep.note_put("rerun", key, value).unwrap();
    }
    conn
}

fn stepped_over(conn: &store::Db) -> i32 {
    conn.raw()
        .prepare_cached(NOTES_UNDER)
        .unwrap()
        .get_status(rusqlite::StatementStatus::FullscanStep)
}

#[test]
fn notes_under_steps_over_no_other_note() {
    let conn = noted();
    for _ in 0..5 {
        let found = Keep::on(&conn).notes_under("rerun", "o#1 ").unwrap();
        assert_eq!(
            found,
            [
                ("o#1 a".to_string(), "1".to_string()),
                ("o#1 b".to_string(), "2".to_string())
            ]
        );
    }
    assert_eq!(stepped_over(&conn), 0);
}

#[test]
fn one_change_reads_one_more_note_and_no_other() {
    let conn = noted();
    let keep = Keep::on(&conn);
    keep.notes_under("rerun", "o#1 ").unwrap();
    keep.note_put("rerun", "o#1 \u{10fffe}é", "4").unwrap();
    assert_eq!(keep.notes_under("rerun", "o#1 ").unwrap().len(), 3);
    keep.note_del_under("rerun", "o#1 ").unwrap();
    assert_eq!(keep.notes_under("rerun", "o#1 ").unwrap(), []);
    assert_eq!(keep.notes("rerun").unwrap().len(), 1);
    assert_eq!(keep.notes("did").unwrap().len(), 500);
    assert_eq!(stepped_over(&conn), 0);
}

#[test]
fn a_note_marks_only_the_pr_it_is_about_as_changed() {
    let conn = store::open(Path::new(":memory:")).unwrap();
    let stamps = || ["o#1", "o#2"].map(|pr| conn.write_stamp(pr).unwrap());
    for (kind, key) in [
        ("said", "o#1/t1"),
        ("review-run", "o#1@2026-12-22T00:00:00Z"),
        ("rerun-of", "o#1 build"),
        ("fixstarts", "fix-o#1-2"),
    ] {
        let [about, other] = stamps();
        Keep::on(&conn).note_put(kind, key, "1").unwrap();
        let after = stamps();
        assert_ne!(after[0], about, "{kind} {key}");
        assert_eq!(after[1], other, "{kind} {key}");
    }
}

#[test]
fn a_note_other_cards_read_too_marks_every_pr_as_changed() {
    let conn = store::open(Path::new(":memory:")).unwrap();
    let stamps = || ["o#1", "o#2"].map(|pr| conn.write_stamp(pr).unwrap());
    for (kind, key) in [
        ("wait", "o#1"),
        ("met", "o#1/deployed"),
        ("mainred", "o:main"),
        ("reread", "pr o#1"),
    ] {
        let before = stamps();
        Keep::on(&conn).note_put(kind, key, "1").unwrap();
        let after = stamps();
        assert_ne!(after[0], before[0], "{kind} {key}");
        assert_ne!(after[1], before[1], "{kind} {key}");
    }
}

#[test]
fn note_append_orders_same_prefix_entries_without_overwriting() {
    let conn = store::open(Path::new(":memory:")).unwrap();
    let keep = Keep::on(&conn);
    keep.note_append("session-did", "s1/000000000100/", "first")
        .unwrap();
    keep.note_append("session-did", "s1/000000000100/", "second")
        .unwrap();
    keep.note_append("session-did", "s1/000000000100/", "third")
        .unwrap();
    keep.note_append("session-did", "s1/000000000101/", "fourth")
        .unwrap();
    let values: Vec<String> = keep
        .notes_under("session-did", "s1/")
        .unwrap()
        .into_iter()
        .map(|(_, value)| value)
        .collect();
    assert_eq!(values, ["first", "second", "third", "fourth"]);
    keep.note_del_under("session-did", "s1/").unwrap();
    assert_eq!(keep.notes_under("session-did", "s1/").unwrap(), []);
    keep.note_append("session-did", "s1/000000000100/", "again")
        .unwrap();
    assert_eq!(keep.notes_under("session-did", "s1/").unwrap().len(), 1);
}

#[test]
fn a_session_asks_while_it_waits_for_approval_or_holds_a_question() {
    let conn = store::open(Path::new(":memory:")).unwrap();
    let keep = Keep::on(&conn);
    session(&conn, "review", "", "o#1", 1);
    assert!(!keep.session_asks("review--o#1-1").unwrap());
    conn.write(|tx| {
        tx.exec(
            "UPDATE sessions SET state = 'waits_for_approval' WHERE id = 'review--o#1-1'",
            store::params![],
        )
    })
    .unwrap();
    assert!(keep.session_asks("review--o#1-1").unwrap());
    assert!(!keep.session_asks("review--o#2-1").unwrap());
    keep.note_put("asking", "s9", "{}").unwrap();
    assert!(keep.session_asks("s9").unwrap());
}

#[test]
fn note_update_serializes_parallel_connections_and_skips_write_on_error() {
    use prw_types::failure::usage;
    use std::collections::BTreeSet;
    use std::sync::{Arc, Barrier};

    let dir = prw_types::fresh_dir("prw-keep-note-update");
    let db_path = dir.join("pr-watch.db");
    let init = store::open(&db_path).unwrap();

    let err = Keep::on(&init)
        .note_update::<usize>(REVIEW_PLAN, "orders#1", |_| Err(usage("bad update")))
        .unwrap_err();
    assert_eq!(err.line, "bad update");
    assert_eq!(
        Keep::on(&init).note_get(REVIEW_PLAN, "orders#1").unwrap(),
        None
    );

    let workers = 8usize;
    let barrier = Arc::new(Barrier::new(workers));
    let mut handles = Vec::new();
    for _ in 0..workers {
        let path = db_path.clone();
        let barrier = Arc::clone(&barrier);
        handles.push(std::thread::spawn(move || {
            let conn = store::open(&path).unwrap();
            barrier.wait();
            Keep::on(&conn)
                .note_update(REVIEW_PLAN, "orders#1", |before| {
                    let next = before
                        .and_then(|raw| raw.parse::<usize>().ok())
                        .unwrap_or(0)
                        + 1;
                    Ok((next.to_string(), next))
                })
                .unwrap()
        }));
    }

    let seen: BTreeSet<usize> = handles.into_iter().map(|h| h.join().unwrap()).collect();
    let expected: BTreeSet<usize> = (1..=workers).collect();
    assert_eq!(seen, expected);
    assert_eq!(
        Keep::on(&init)
            .note_get(REVIEW_PLAN, "orders#1")
            .unwrap()
            .as_deref(),
        Some("8")
    );
    let _ = std::fs::remove_dir_all(&dir);
}
