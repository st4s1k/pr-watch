use super::*;

/// A key's accepted moves, as (from, to, at), version counted from 1.
fn history(steps: &[(&str, &str, i64)]) -> (Connection, Kept) {
    let conn = Connection::open_in_memory().expect("memory db");
    conn.execute(
            "CREATE TABLE moves (id INTEGER PRIMARY KEY, tbl TEXT, key TEXT, frm TEXT, \"to\" TEXT, at INTEGER,
             version INTEGER, refused INTEGER)",
            [],
        )
        .expect("moves");
    for (n, (from, to, at)) in steps.iter().enumerate() {
        conn.execute(
                "INSERT INTO moves (tbl, key, frm, \"to\", at, version, refused) VALUES ('pr', 'r#1', ?1, ?2, ?3, ?4, 0)",
                params![from, to, at, n as i64 + 1],
            )
            .expect("move");
    }
    let (_, last, at) = steps[steps.len() - 1];
    let kept = Kept {
        state: last.into(),
        version: steps.len() as i64,
        since: at,
        job: String::new(),
        parked: false,
        parked_at: 0,
        why: String::new(),
    };
    (conn, kept)
}

#[test]
fn a_trip_through_behind_main_keeps_the_first_entry() {
    let (conn, kept) = history(&[
        ("approved", "fixing", 100),
        ("fixing", "behind_main", 460),
        ("behind_main", "fixing", 477),
    ]);
    assert_eq!(
        kept.held_since(&conn, "pr", "r#1", "behind_main").unwrap(),
        100
    );
}

#[test]
fn a_trip_through_another_state_starts_again() {
    let (conn, kept) = history(&[
        ("approved", "fixing", 100),
        ("fixing", "waiting", 460),
        ("waiting", "fixing", 477),
    ]);
    assert_eq!(
        kept.held_since(&conn, "pr", "r#1", "behind_main").unwrap(),
        477
    );
}

/// A step row and its moves as the db keeps them: (event, from, to, why, refused) per move, then the row's park
/// and why.
fn step_row(moves: &[(&str, &str, &str, &str, bool)], parked: bool, why: &str) -> Connection {
    let conn = Connection::open_in_memory().expect("memory db");
    conn.execute_batch(
            "CREATE TABLE states (tbl TEXT, key TEXT, state TEXT, version INTEGER, why TEXT, parked INTEGER,
             parked_at INTEGER, PRIMARY KEY (tbl, key));
             CREATE TABLE moves (id INTEGER PRIMARY KEY, tbl TEXT, key TEXT, event TEXT, frm TEXT, \"to\" TEXT,
             why TEXT, refused INTEGER)",
        )
        .expect("tables");
    for (event, from, to, why, refused) in moves {
        conn.execute(
                "INSERT INTO moves (tbl, key, event, frm, \"to\", why, refused) VALUES ('step', 'SHOP-12', ?1, ?2, ?3, ?4, ?5)",
                params![event, from, to, why, refused],
            )
            .expect("move");
    }
    conn.execute(
        "INSERT INTO states VALUES ('step', 'SHOP-12', 'done', 8, ?1, ?2, ?3)",
        params![why, parked, if parked { 500 } else { 0 }],
    )
    .expect("state");
    conn
}

fn park_and_why(conn: &Connection) -> (bool, String) {
    conn.query_row(
        "SELECT parked + parked_at, why FROM states WHERE key = 'SHOP-12'",
        [],
        |row| Ok((row.get::<_, i64>(0)? != 0, row.get(1)?)),
    )
    .expect("row")
}

const REFUSAL: &str = "SHOP-12 is Done: claimed by you is not a next step from there";
const DELIVERED: (&str, &str, &str, &str, bool) = (
    "delivered",
    "finishing",
    "done",
    "its session reports done",
    false,
);

const CLAIMED: Refused = Refused {
    tbl: "step",
    event: "claimed",
};

#[test]
fn a_row_parked_by_a_refused_claim_loses_the_park_and_takes_back_its_last_why() {
    let mut conn = step_row(
        &[DELIVERED, ("claimed", "done", "", REFUSAL, true)],
        true,
        REFUSAL,
    );
    assert_eq!(CLAIMED.unpark(&mut conn).unwrap(), 1);
    assert_eq!(
        park_and_why(&conn),
        (false, "its session reports done".into())
    );
    // run again, it changes nothing
    assert_eq!(CLAIMED.unpark(&mut conn).unwrap(), 0);
    assert_eq!(
        park_and_why(&conn),
        (false, "its session reports done".into())
    );
}

#[test]
fn a_row_parked_for_another_reason_stays_parked() {
    let mut conn = step_row(
        &[DELIVERED, ("claimed", "done", "", REFUSAL, true)],
        true,
        "its session ended twice",
    );
    assert_eq!(CLAIMED.unpark(&mut conn).unwrap(), 0);
    assert_eq!(
        park_and_why(&conn),
        (true, "its session ended twice".into())
    );
}

#[test]
fn a_row_parked_with_a_line_loses_that_park_alone_and_takes_back_its_last_why() {
    let line = "Fixing for over 70 minutes: parked";
    let mut conn = step_row(&[DELIVERED], true, line);
    assert!(!ParkedLine {
        tbl: "step",
        key: "SHOP-12",
        line: "another line"
    }
    .unpark(&mut conn)
    .unwrap());
    assert_eq!(park_and_why(&conn), (true, line.into()));
    assert!(ParkedLine {
        tbl: "step",
        key: "SHOP-12",
        line
    }
    .unpark(&mut conn)
    .unwrap());
    assert_eq!(
        park_and_why(&conn),
        (false, "its session reports done".into())
    );
    // run again, it changes nothing
    assert!(!ParkedLine {
        tbl: "step",
        key: "SHOP-12",
        line
    }
    .unpark(&mut conn)
    .unwrap());
}
