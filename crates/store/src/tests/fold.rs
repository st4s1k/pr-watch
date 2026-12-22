use super::*;
use crate::keep::{Keep, MERGES_AFTER_PR};
use crate::say::Say;
use crate::store::Db;

fn open_db() -> Db {
    let conn = rusqlite::Connection::open_in_memory().expect("memory db");
    for step in crate::store::STEPS {
        conn.execute_batch(step).expect("schema step");
    }
    Db::from(conn)
}

fn seed_pr(db: &Db, key: &str, reply_id: i64, session_id: &str) {
    db.write(|tx| {
        tx.exec(
            "INSERT INTO states (tbl, key, state, version, since, \"by\", why)
             VALUES ('pr', ?1, 'reviewing', 1, 100, 'app', 'seen')",
            [key],
        )?;
        tx.exec(
            "INSERT INTO replies (id, key, thread, body, at)
             VALUES (?1, ?2, 't1', 'hello', 100)",
            params![reply_id, key],
        )?;
        tx.exec(
            "INSERT INTO states (tbl, key, state, version, since, \"by\", why)
             VALUES ('say', ?1, 'due', 1, 100, 'app', 'waiting')",
            [format!("{key}/reply/{reply_id}")],
        )?;
        tx.exec(
            "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state)
             VALUES (?1, 'review', ?2, ?2, 'j1', 'h', 'c', 100, 'running')",
            params![session_id, key],
        )?;
        tx.exec(
            "INSERT INTO pr_links (pr, ticket, story, sprint)
             VALUES (?1, 'SHOP-1', 'SHOP-0', 'S1')",
            [key],
        )?;
        Ok::<_, crate::store::SqlError>(())
    })
    .expect("seed");
}

#[test]
fn fold_moves_replies_say_states_and_sessions_and_leaves_pr_links() {
    let mut db = open_db();
    seed_pr(&db, "acme/orders#1", 7, "sess-1");

    assert!(Fold::run(&mut db, "acme/orders#1", "orders#1").unwrap());

    let rx = db.rx();
    let count = |sql: &str, key: &str| -> i64 { rx.query_row(sql, [key], |r| r.get(0)).unwrap() };

    assert_eq!(
        count(
            "SELECT COUNT(*) FROM states WHERE tbl = 'pr' AND key = ?1",
            "orders#1"
        ),
        1
    );
    assert_eq!(
        count(
            "SELECT COUNT(*) FROM states WHERE tbl = 'pr' AND key = ?1",
            "acme/orders#1"
        ),
        0
    );

    assert_eq!(
        count("SELECT COUNT(*) FROM replies WHERE key = ?1", "orders#1"),
        1
    );
    assert_eq!(
        count(
            "SELECT COUNT(*) FROM replies WHERE key = ?1",
            "acme/orders#1"
        ),
        0
    );

    assert_eq!(
        count(
            "SELECT COUNT(*) FROM states WHERE tbl = 'say' AND key = ?1",
            "orders#1/reply/7"
        ),
        1
    );
    assert_eq!(
        count(
            "SELECT COUNT(*) FROM states WHERE tbl = 'say' AND key = ?1",
            "acme/orders#1/reply/7"
        ),
        0
    );

    assert_eq!(
        count("SELECT COUNT(*) FROM sessions WHERE pr = ?1", "orders#1"),
        1
    );
    assert_eq!(
        count(
            "SELECT COUNT(*) FROM sessions WHERE pr = ?1",
            "acme/orders#1"
        ),
        0
    );

    assert_eq!(
        count("SELECT COUNT(*) FROM pr_links WHERE pr = ?1", "orders#1"),
        0
    );
    assert_eq!(
        count(
            "SELECT COUNT(*) FROM pr_links WHERE pr = ?1 AND ticket = 'SHOP-1' AND story = 'SHOP-0' AND sprint = 'S1'",
            "acme/orders#1"
        ),
        1
    );
}

#[test]
fn fold_into_existing_pr_keeps_waiting_replies_and_sessions() {
    let mut db = open_db();
    seed_pr(&db, "acme/orders#1", 7, "sess-1");
    db.write(|tx| {
        tx.exec(
            "INSERT INTO states (tbl, key, state, version, since, \"by\", why)
             VALUES ('pr', 'orders#1', 'reviewing', 1, 200, 'app', 'seen')",
            [],
        )?;
        Ok::<_, crate::store::SqlError>(())
    })
    .expect("seed existing");

    assert!(Fold::run(&mut db, "acme/orders#1", "orders#1").unwrap());

    let rx = db.rx();
    let count = |sql: &str, key: &str| -> i64 { rx.query_row(sql, [key], |r| r.get(0)).unwrap() };

    assert_eq!(
        count("SELECT COUNT(*) FROM replies WHERE key = ?1", "orders#1"),
        1
    );
    assert_eq!(
        count(
            "SELECT COUNT(*) FROM replies WHERE key = ?1",
            "acme/orders#1"
        ),
        0
    );

    assert_eq!(
        count(
            "SELECT COUNT(*) FROM states WHERE tbl = 'say' AND key = ?1",
            "orders#1/reply/7"
        ),
        1
    );
    assert_eq!(
        count(
            "SELECT COUNT(*) FROM states WHERE tbl = 'say' AND key = ?1",
            "acme/orders#1/reply/7"
        ),
        0
    );

    assert_eq!(
        count("SELECT COUNT(*) FROM sessions WHERE pr = ?1", "orders#1"),
        1
    );
    assert_eq!(
        count(
            "SELECT COUNT(*) FROM sessions WHERE pr = ?1",
            "acme/orders#1"
        ),
        0
    );

    assert_eq!(
        count("SELECT COUNT(*) FROM pr_links WHERE pr = ?1", "orders#1"),
        0
    );
    assert_eq!(
        count(
            "SELECT COUNT(*) FROM pr_links WHERE pr = ?1 AND ticket = 'SHOP-1' AND story = 'SHOP-0' AND sprint = 'S1'",
            "acme/orders#1"
        ),
        1
    );
}

const OLD: &str = "orders#7";
const NEW: &str = "shop#7";
const LOCK: &str = r#"{"id":"9001","session":"s1"}"#;

fn seed_row(db: &Db, tbl: &str, key: &str, state: &str) {
    db.write(|tx| {
        tx.exec(
            "INSERT INTO states (tbl, key, state, version, since, \"by\", why)
             VALUES (?1, ?2, ?3, 1, 100, 'app', 'seen')",
            params![tbl, key, state],
        )
    })
    .expect("seed row");
}

fn seed_pass(db: &Db, key: &str) {
    seed_row(db, "pass", key, "running");
    db.write(|tx| {
        tx.exec(
            "INSERT INTO moves (tbl, key, event, frm, \"to\", \"by\", at, why, version)
             VALUES ('pass', ?1, 'start', 'queued', 'running', 'app', 100, 'its turn', 1)",
            [key],
        )
    })
    .expect("seed move");
    Keep::on(db)
        .put_picture("pass", key, 100, "{}")
        .expect("seed picture");
}

fn seed_notes(db: &Db, notes: &[(&str, &str, &str)]) {
    for (kind, key, value) in notes {
        Keep::on(db).note_put(kind, key, value).expect("seed note");
    }
}

fn seed_push_note(db: &Db, key: &str, text: &str, state: &str) {
    seed_notes(db, &[(PUSH_NOTE, key, text)]);
    seed_row(db, "say", &Say::note_key(key), state);
}

fn rows_of(db: &Db, key: &str) -> Vec<String> {
    let under = [format!("{key}/"), format!("{key}@"), format!("{key} ")];
    let rx = db.rx();
    let mut rows: Vec<String> = rx
        .query_map(
            "SELECT 'states ' || tbl, key, state FROM states
             UNION ALL SELECT 'moves ' || tbl, key, event FROM moves
             UNION ALL SELECT 'pictures ' || tbl, key, facts FROM pictures
             UNION ALL SELECT 'note ' || substr(name, 6, instr(substr(name, 6), ':') - 1),
                 substr(name, 6 + instr(substr(name, 6), ':')), value FROM serve",
            [],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                ))
            },
        )
        .expect("rows")
        .into_iter()
        .filter(|(_, at, _)| at == key || under.iter().any(|start| at.starts_with(start)))
        .map(|(place, at, value)| format!("{place} {}={value}", &at[key.len()..]))
        .collect();
    rows.sort();
    rows
}

fn note(db: &Db, kind: &str, key: &str) -> Option<String> {
    Keep::on(db).note_get(kind, key).expect("note")
}

#[test]
fn a_new_short_name_moves_the_review_and_every_note_of_the_pr() {
    let mut db = open_db();
    seed_row(&db, "pr", OLD, "reviewing");
    seed_pass(&db, OLD);
    seed_notes(
        &db,
        &[
            ("review-lock", OLD, LOCK),
            ("review-claim", OLD, "s1"),
            ("review-done", OLD, "a000007"),
            ("staged_message", OLD, "Cap the months"),
            ("said", "orders#7/t1", "fixed it"),
            ("finding", "orders#7/t1", "the cap is wrong"),
            ("review-run", "orders#7@2026-12-22T00:00:00Z", "{}"),
            ("rerun-of", "orders#7 build", "{}"),
            ("short-done", "orders#7/checks", "abc1230 build"),
            ("short-done-before", "orders#7/checks", "def4560 lint"),
            ("short-comment", "orders#7/checks", "7001"),
        ],
    );

    assert!(Fold::run(&mut db, OLD, NEW).unwrap());

    assert_eq!(
        rows_of(&db, NEW),
        [
            "moves pass =start",
            "note finding /t1=the cap is wrong",
            "note rerun-of  build={}",
            "note review-claim =s1",
            "note review-done =a000007",
            r#"note review-lock ={"id":"9001","session":"s1"}"#,
            "note review-run @2026-12-22T00:00:00Z={}",
            "note said /t1=fixed it",
            "note short-comment /checks=7001",
            "note short-done /checks=abc1230 build",
            "note short-done-before /checks=def4560 lint",
            "note staged_message =Cap the months",
            "pictures pass ={}",
            "states pass =running",
            "states pr =reviewing",
        ]
    );
    assert_eq!(rows_of(&db, OLD), [""; 0]);
}

#[test]
fn a_new_short_name_moves_a_push_note_with_its_text() {
    let mut db = open_db();
    seed_row(&db, "pr", OLD, "reviewing");
    seed_push_note(&db, OLD, "Pushed the cap", "due");

    assert!(Fold::run(&mut db, OLD, NEW).unwrap());

    assert_eq!(
        rows_of(&db, NEW),
        [
            "note push_note =Pushed the cap",
            "states pr =reviewing",
            "states say /note=due",
        ]
    );
    assert_eq!(rows_of(&db, OLD), [""; 0]);
}

#[test]
fn a_new_short_name_leaves_the_notes_of_other_prs_and_of_jobs() {
    let mut db = open_db();
    seed_row(&db, "pr", OLD, "reviewing");
    let others = [
        ("said", "orders#77", "another number"),
        ("said", "orders#77/t1", "another number's thread"),
        ("said", "shop/orders#7", "another repo"),
        ("said", "shop/orders#7/t1", "another repo's thread"),
        ("fixoff", "orders#7-2", "a job"),
    ];
    seed_notes(&db, &others);

    assert!(Fold::run(&mut db, OLD, NEW).unwrap());

    for (kind, key, value) in others {
        assert_eq!(note(&db, kind, key).as_deref(), Some(value), "{kind} {key}");
    }
    assert_eq!(rows_of(&db, NEW), ["states pr =reviewing"]);
}

#[test]
fn a_pr_known_under_both_names_drops_the_old_review_and_keeps_the_push_note() {
    let mut db = open_db();
    seed_row(&db, "pr", OLD, "reviewing");
    seed_row(&db, "pr", NEW, "merging");
    seed_pass(&db, OLD);
    seed_notes(
        &db,
        &[
            ("review-lock", OLD, LOCK),
            ("said", "orders#7/t1", "fixed it"),
            ("review-run", "orders#7@2026-12-22T00:00:00Z", "{}"),
            ("rerun-of", "orders#7 build", "{}"),
        ],
    );
    seed_push_note(&db, OLD, "Pushed the cap", "due");

    assert!(Fold::run(&mut db, OLD, NEW).unwrap());

    assert_eq!(
        rows_of(&db, NEW),
        [
            "note push_note =Pushed the cap",
            "states pr =merging",
            "states say /note=due",
        ]
    );
    assert_eq!(rows_of(&db, OLD), [""; 0]);
}

#[test]
fn a_pr_known_under_both_names_keeps_its_own_push_note() {
    let mut db = open_db();
    seed_row(&db, "pr", OLD, "reviewing");
    seed_row(&db, "pr", NEW, "merging");
    seed_push_note(&db, OLD, "the old text", "due");
    seed_push_note(&db, NEW, "its own text", "posted");

    assert!(Fold::run(&mut db, OLD, NEW).unwrap());

    assert_eq!(
        rows_of(&db, NEW),
        [
            "note push_note =its own text",
            "states pr =merging",
            "states say /note=posted",
        ]
    );
    assert_eq!(rows_of(&db, OLD), [""; 0]);
}

#[test]
fn a_pr_known_under_both_names_keeps_the_marks_of_each_look_it_has_and_takes_the_others() {
    let mut db = open_db();
    seed_row(&db, "pr", OLD, "reviewing");
    seed_row(&db, "pr", NEW, "merging");
    seed_notes(
        &db,
        &[
            ("short-done", "orders#7/checks", "abc1230 build"),
            ("short-done-before", "orders#7/checks", "def4560 lint"),
            ("short-comment", "orders#7/checks", "7001"),
            ("short-done", "orders#7/conflict", "abc1230"),
            ("short-done-before", "orders#7/conflict", "def4560"),
            ("short-comment", "orders#7/conflict", "7002"),
            ("short-done", "shop#7/conflict", "fed9870"),
        ],
    );

    assert!(Fold::run(&mut db, OLD, NEW).unwrap());

    assert_eq!(
        rows_of(&db, NEW),
        [
            "note short-comment /checks=7001",
            "note short-done /checks=abc1230 build",
            "note short-done /conflict=fed9870",
            "note short-done-before /checks=def4560 lint",
            "states pr =merging",
        ]
    );
    assert_eq!(rows_of(&db, OLD), [""; 0]);
}

#[test]
fn a_pr_that_waits_for_the_moved_pr_waits_for_its_new_name() {
    for known_under_both in [false, true] {
        let mut db = open_db();
        seed_row(&db, "pr", OLD, "reviewing");
        if known_under_both {
            seed_row(&db, "pr", NEW, "reviewing");
        }
        seed_notes(
            &db,
            &[
                (WAITS_FOR_PR, "billing#3", OLD),
                (WAITS_FOR_PR, "billing#4", "orders#77"),
                ("said", "billing#3/t1", OLD),
            ],
        );

        assert!(Fold::run(&mut db, OLD, NEW).unwrap());

        assert_eq!(note(&db, WAITS_FOR_PR, "billing#3").as_deref(), Some(NEW));
        assert_eq!(
            note(&db, WAITS_FOR_PR, "billing#4").as_deref(),
            Some("orders#77")
        );
        assert_eq!(note(&db, "said", "billing#3/t1").as_deref(), Some(OLD));
    }
}

#[test]
fn a_pr_that_merges_after_the_moved_pr_merges_after_its_new_name() {
    for known_under_both in [false, true] {
        let mut db = open_db();
        seed_row(&db, "pr", OLD, "reviewing");
        if known_under_both {
            seed_row(&db, "pr", NEW, "reviewing");
        }
        seed_notes(
            &db,
            &[
                (MERGES_AFTER_PR, "billing#4/orders#7", OLD),
                (MERGES_AFTER_PR, "billing#4/orders#77", "orders#77"),
                (MERGES_AFTER_PR, "billing#4/PRJ-9", "PRJ-9"),
            ],
        );

        assert!(Fold::run(&mut db, OLD, NEW).unwrap());

        assert_eq!(
            Keep::on(&db)
                .notes_under(MERGES_AFTER_PR, "billing#4/")
                .unwrap(),
            [
                ("billing#4/PRJ-9".to_string(), "PRJ-9".to_string()),
                ("billing#4/orders#77".to_string(), "orders#77".to_string()),
                ("billing#4/shop#7".to_string(), NEW.to_string()),
            ]
        );
    }
}

#[test]
fn a_merge_order_kept_under_both_names_becomes_one() {
    let mut db = open_db();
    seed_row(&db, "pr", OLD, "reviewing");
    seed_notes(
        &db,
        &[
            (MERGES_AFTER_PR, "billing#4/orders#7", OLD),
            (MERGES_AFTER_PR, "billing#4/shop#7", NEW),
        ],
    );

    assert!(Fold::run(&mut db, OLD, NEW).unwrap());

    assert_eq!(
        Keep::on(&db).notes(MERGES_AFTER_PR).unwrap(),
        [("billing#4/shop#7".to_string(), NEW.to_string())]
    );
}

const NOT_PR_KEYED: &[(&str, &str)] = &[
    (
        "errors",
        "key is an error dedup key and pr is an integer PR number",
    ),
    ("memory", "key is a memory entry name"),
    (
        "pr_links",
        "History writes and reads a link under the owner/repo key of GitHub's search, never under the repo's short name",
    ),
];

#[test]
fn every_pr_keyed_table_in_the_schema_is_on_the_list() {
    let db = open_db();
    let rx = db.rx();
    let tables: Vec<String> = rx
        .query_map(
            "SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%' ORDER BY name",
            [],
            |r| r.get(0),
        )
        .unwrap();

    let listed: std::collections::HashSet<&str> = PR_TABLES.iter().map(|e| e.table).collect();
    let excluded: std::collections::HashSet<&str> =
        NOT_PR_KEYED.iter().map(|(name, _)| *name).collect();

    let mut missing = Vec::new();
    for table in &tables {
        let cols: Vec<String> = rx
            .query_map(&format!("PRAGMA table_info({table})"), [], |r| r.get(1))
            .unwrap();
        let has_pr_or_key = cols.iter().any(|c| c == "pr" || c == "key");
        if has_pr_or_key && !listed.contains(table.as_str()) && !excluded.contains(table.as_str()) {
            missing.push(table.clone());
        }
    }
    assert!(
        missing.is_empty(),
        "tables with a pr or key column missing from PR_TABLES or NOT_PR_KEYED: {missing:?}"
    );
}
