use super::*;
use prw_core::session::Kind;

fn record(pr: &str, key: &str, folder: &str) -> Record {
    Record {
        pr: pr.into(),
        key: key.into(),
        folder: folder.into(),
        ..Record::default()
    }
}

#[test]
fn a_session_knows_its_repo_from_its_pr() {
    assert_eq!(record("orders#5", "", "").repo(), "orders");
}

#[test]
fn a_session_knows_its_repo_from_its_part_key() {
    assert_eq!(record("", "ABC-7@orders", "").repo(), "orders");
}

#[test]
fn a_session_knows_its_repo_from_its_ticket_folder() {
    let folder = "/s/checkouts/tickets/orders-ABC-7";
    assert_eq!(record("", "ABC-7", folder).repo(), "orders");
    assert_eq!(record("", "ABC-7", "/s/other").repo(), "");
    assert_eq!(record("", "ABC-7", "").repo(), "");
}

#[test]
fn a_late_word_leaves_an_ended_session_ended() {
    let dir =
        StateDir::new(std::env::temp_dir().join(format!("prw-record-{}-late", std::process::id())));
    let mut conn = prw_core::store::open(&dir.join("pr-watch.db")).unwrap();
    let wanted = Record {
        id: "late".into(),
        pr: "orders#5".into(),
        kind: Kind::Plan,
        state: "starting".into(),
        ..Record::default()
    };
    Record::claim(&mut conn, &wanted, false).unwrap();
    Record::set_state(&mut conn, "late", Session::Ended).unwrap();
    let late = Change {
        state: Some(Session::Working),
        event: "prompt",
        heard: true,
        ..Change::default()
    };
    Record::change(&mut conn, "late", &late, 100).unwrap();
    assert_eq!(Record::get(&conn, "late").unwrap().unwrap().state, "ended");
}

#[test]
fn a_renamed_session_takes_what_keys_on_its_name_and_a_kept_name_refuses() {
    let dir = StateDir::new(
        std::env::temp_dir().join(format!("prw-record-{}-rename", std::process::id())),
    );
    let mut conn = prw_core::store::open(&dir.join("pr-watch.db")).unwrap();
    for id in ["A-1-a-plan", "A-1-b-plan"] {
        let wanted = Record {
            id: id.into(),
            kind: Kind::Plan,
            state: "starting".into(),
            ..Record::default()
        };
        Record::claim(&mut conn, &wanted, false).unwrap();
    }
    conn.execute_batch(
        "INSERT INTO states (tbl, key, state, version, since, \"by\", why) VALUES ('step', 'A-1', 'plan', 1, 0, 'session:A-1-a-plan', '');
         INSERT INTO moves (tbl, key, event, frm, \"to\", \"by\", at, why, version) VALUES ('step', 'A-1', 'plan', 'read', 'plan', 'session:A-1-a-plan', 0, '', 1);
         INSERT INTO chats (id, spec, args, session, state, at, last) VALUES ('c', 's', '', 'A-1-a-plan', 'stopped', 0, 0);
         INSERT INTO chat_asks (chat, session, n, at, text, state) VALUES ('c', 'A-1-a-plan', 1, 0, 'Which?', 'open');",
    )
    .unwrap();
    assert!(Record::rename(&mut conn, "A-1-a-plan", "A-1-b-plan").is_err());
    assert!(
        Record::get(&conn, "A-1-a-plan").unwrap().is_some(),
        "a refusal renames nothing"
    );

    Record::rename(&mut conn, "A-1-a-plan", "A-1-c-plan").unwrap();
    assert!(Record::get(&conn, "A-1-a-plan").unwrap().is_none());
    assert!(Record::get(&conn, "A-1-c-plan").unwrap().is_some());
    let count = |sql: &str| -> i64 { conn.query_row(sql, [], |row| row.get(0)).unwrap() };
    for (table, column, value) in [
        ("states", "\"by\"", "session:A-1-c-plan"),
        ("moves", "\"by\"", "session:A-1-c-plan"),
        ("chats", "session", "A-1-c-plan"),
        ("chat_asks", "session", "A-1-c-plan"),
    ] {
        assert_eq!(
            count(&format!(
                "SELECT COUNT(*) FROM {table} WHERE {column} = '{value}'"
            )),
            1,
            "{table}"
        );
    }
}
