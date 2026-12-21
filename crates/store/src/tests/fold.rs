use super::*;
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
