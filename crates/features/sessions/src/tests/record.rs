use super::*;
use prw_core::session::Kind;

fn memory() -> Db {
    prw_store::store::open(std::path::Path::new(":memory:")).unwrap()
}

fn sid(id: &str) -> prw_types::SessionId {
    id.parse().unwrap()
}

fn record(pr: &str, key: &str, folder: &str) -> Record {
    Record {
        pr: pr.into(),
        key: SessionKey::parse(key),
        folder: folder.into(),
        ..Record::new(sid("test-1"))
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
    let mut conn = memory();
    let wanted = Record {
        pr: "orders#5".into(),
        kind: Kind::Plan,
        state: "starting".into(),
        ..Record::new(sid("late"))
    };
    Record::claim(&mut conn, &wanted, false).unwrap();
    Record::set_state(&mut conn, &sid("late"), Session::Ended).unwrap();
    let late = Change {
        state: Some(Session::Working),
        event: "prompt",
        heard: true,
        ..Change::default()
    };
    Record::change(&mut conn, &sid("late"), &late, 100).unwrap();
    assert_eq!(
        Record::get(&conn, &sid("late")).unwrap().unwrap().state,
        "ended"
    );
}

#[test]
fn a_renamed_session_takes_what_keys_on_its_name_and_a_kept_name_refuses() {
    let mut conn = memory();
    for id in ["A-1-a-plan", "A-1-b-plan"] {
        let wanted = Record {
            kind: Kind::Plan,
            state: "starting".into(),
            ..Record::new(sid(id))
        };
        Record::claim(&mut conn, &wanted, false).unwrap();
    }
    conn.write(|tx| {
        for sql in [
            "INSERT INTO states (tbl, key, state, version, since, \"by\", why) VALUES ('step', 'A-1', 'plan', 1, 0, 'session:A-1-a-plan', '')",
            "INSERT INTO moves (tbl, key, event, frm, \"to\", \"by\", at, why, version) VALUES ('step', 'A-1', 'plan', 'read', 'plan', 'session:A-1-a-plan', 0, '', 1)",
            "INSERT INTO chats (id, spec, args, session, state, at, last) VALUES ('c', 's', '', 'A-1-a-plan', 'stopped', 0, 0)",
            "INSERT INTO chat_asks (chat, session, n, at, text, state) VALUES ('c', 'A-1-a-plan', 1, 0, 'Which?', 'open')",
        ] {
            tx.exec(sql, [])?;
        }
        Ok::<_, prw_store::store::SqlError>(())
    })
    .unwrap();
    assert!(Record::rename(&mut conn, &sid("A-1-a-plan"), &sid("A-1-b-plan")).is_err());
    assert!(
        Record::get(&conn, &sid("A-1-a-plan")).unwrap().is_some(),
        "a refusal renames nothing"
    );

    Record::rename(&mut conn, &sid("A-1-a-plan"), &sid("A-1-c-plan")).unwrap();
    assert!(Record::get(&conn, &sid("A-1-a-plan")).unwrap().is_none());
    assert!(Record::get(&conn, &sid("A-1-c-plan")).unwrap().is_some());
    let count = |sql: &str| -> i64 { conn.rx().query_row(sql, [], |row| row.get(0)).unwrap() };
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

fn claimed_by(conn: &mut Db, id: &str, kind: Kind, key: &str, pr: &str) -> Claim {
    let wanted = Record {
        kind,
        key: SessionKey::parse(key),
        pr: pr.into(),
        state: "starting".into(),
        ..Record::new(sid(id))
    };
    Record::claim(conn, &wanted, false).unwrap()
}

#[test]
fn a_running_chat_does_not_block_ticket_claim_or_autofix() {
    let mut conn = memory();
    let ticket_chat = claimed_by(
        &mut conn,
        "API-5110-orders-ticket-chat",
        Kind::Chat,
        "API-5110",
        "",
    );
    let pr_chat = claimed_by(
        &mut conn,
        "orders-186-pr-chat",
        Kind::Chat,
        "",
        "orders#186",
    );
    assert_eq!(
        ticket_chat,
        Claim::Placed(sid("API-5110-orders-ticket-chat"))
    );
    assert_eq!(pr_chat, Claim::Placed(sid("orders-186-pr-chat")));

    assert_eq!(
        claimed_by(
            &mut conn,
            "API-5110-orders-plan",
            Kind::Plan,
            "API-5110",
            ""
        ),
        Claim::Placed(sid("API-5110-orders-plan"))
    );
    assert_eq!(
        claimed_by(&mut conn, "orders-186-fix", Kind::Fix, "", "orders#186"),
        Claim::Placed(sid("orders-186-fix"))
    );
    assert_eq!(
        claimed_by(
            &mut conn,
            "orders-186-pr-chat-2",
            Kind::Chat,
            "",
            "orders#186"
        ),
        Claim::Has(sid("orders-186-pr-chat")),
        "a second chat on the same card finds the one that runs"
    );

    for id in ["orders-186-fix", "API-5110-orders-plan"] {
        Record::set_state(&mut conn, &sid(id), Session::Ended).unwrap();
    }
    assert!(Record::worker_of_pr(&conn, "orders#186").unwrap().is_none());
    assert!(Record::of_pr(&conn, "orders#186").unwrap().is_none());
    assert!(Record::of_word(&conn, "API-5110").unwrap().is_none());
    assert!(Record::story_of(&conn, &"API-5110".parse().unwrap())
        .unwrap()
        .is_none());
}

#[test]
fn a_stopped_chat_takes_up_only_its_own_session_never_another_chats_on_the_card() {
    let mut conn = memory();
    let chat = |id: &str, since: i64| Record {
        kind: Kind::Chat,
        key: SessionKey::parse("API-5110"),
        since,
        state: "starting".into(),
        ..Record::new(id.parse().unwrap())
    };
    let (older, newer) = ("API-5110-ticket-chat", "API-5110-ticket-chat-2");
    for (id, since) in [(older, 1), (newer, 2)] {
        Record::claim(&mut conn, &chat(id, since), false).unwrap();
        Record::set_state(&mut conn, &id.parse().unwrap(), Session::Ended).unwrap();
    }

    assert_eq!(
        Record::claim_chat(&mut conn, &chat(older, 3), Some(&older.parse().unwrap())).unwrap(),
        Claim::Resumed(older.parse().unwrap()),
        "the chat that owns the older session goes on in it, not in the newest of the card"
    );
    Record::set_state(&mut conn, &older.parse().unwrap(), Session::Ended).unwrap();
    assert_eq!(
        Record::claim_chat(&mut conn, &chat("API-5110-ticket-chat-3", 4), None).unwrap(),
        Claim::Placed("API-5110-ticket-chat-3".parse().unwrap()),
        "a new chat on the card starts a session of its own"
    );
}

#[test]
fn a_chat_takes_up_its_own_session_whatever_its_name_and_names_a_new_one_by_the_job() {
    let mut conn = memory();
    let old = Record {
        kind: Kind::Chat,
        key: SessionKey::parse("0a1b2c3d"),
        since: 1,
        state: "starting".into(),
        ..Record::new("0a1b2c3d-chat".parse().unwrap())
    };
    Record::claim(&mut conn, &old, false).unwrap();
    Record::set_state(&mut conn, &old.id, Session::Ended).unwrap();
    let ticket_chat = |since: i64| Record {
        kind: Kind::Chat,
        key: SessionKey::parse("API-5110"),
        since,
        state: "starting".into(),
        ..Record::new("API-5110-orders-ticket-chat".parse().unwrap())
    };

    assert_eq!(
        Record::claim_chat(
            &mut conn,
            &ticket_chat(2),
            Some(&"0a1b2c3d-chat".parse().unwrap())
        )
        .unwrap(),
        Claim::Resumed("0a1b2c3d-chat".parse().unwrap()),
        "a chat from before the names went on in its own session"
    );
    Record::set_state(&mut conn, &"0a1b2c3d-chat".parse().unwrap(), Session::Ended).unwrap();
    assert_eq!(
        Record::claim_chat(&mut conn, &ticket_chat(3), None).unwrap(),
        Claim::Placed("API-5110-orders-ticket-chat".parse().unwrap()),
        "a chat with no session of its own is named by its job"
    );
    Record::set_state(
        &mut conn,
        &"API-5110-orders-ticket-chat".parse().unwrap(),
        Session::Ended,
    )
    .unwrap();
    assert_eq!(
        Record::claim_chat(
            &mut conn,
            &ticket_chat(4),
            Some(&"no-such-session".parse().unwrap())
        )
        .unwrap(),
        Claim::Placed("API-5110-orders-ticket-chat-2".parse().unwrap()),
        "a session that is not there is no session to take up"
    );
}

#[test]
fn every_live_state_that_refuses_a_start_is_named_as_holding_the_pr() {
    for state in ["starting", "working", "waits_for_approval", "idle"] {
        let mut conn = memory();
        claimed_by(&mut conn, "orders-201-fix", Kind::Fix, "", "orders#201");
        conn.write(|tx| tx.exec("UPDATE sessions SET state = ?1", [state]))
            .unwrap();
        let holding =
            Record::holding(&conn, "orders#201", &SessionKey::Empty, Kind::Review).unwrap();
        let named: Vec<_> = holding
            .iter()
            .map(|held| (held.id.as_str(), held.state.as_str()))
            .collect();
        assert_eq!(named, [("orders-201-fix", state)]);
        assert_eq!(
            claimed_by(
                &mut conn,
                "orders-201-review",
                Kind::Review,
                "",
                "orders#201"
            ),
            Claim::Has("orders-201-fix".parse().unwrap()),
            "{state}"
        );
    }
}

#[test]
fn a_session_started_again_for_a_new_pass_keeps_that_pass() {
    let mut conn = memory();
    let mut wanted = Record {
        pr: "orders#5".into(),
        kind: Kind::Review,
        pass: options::Pass::Recheck,
        ..Record::new("again".parse().unwrap())
    };
    Record::claim(&mut conn, &wanted, true).unwrap();
    Record::set_state(&mut conn, &"again".parse().unwrap(), Session::Ended).unwrap();
    wanted.pass = options::Pass::MineRecheck;
    Record::claim(&mut conn, &wanted, true).unwrap();
    let kept = Record::get(&conn, &"again".parse().unwrap())
        .unwrap()
        .unwrap();
    assert_eq!(kept.pass, options::Pass::MineRecheck);
}

#[test]
fn a_local_work_session_runs_beside_the_ticket_build_and_never_beside_another_local_one() {
    let mut conn = memory();
    let build = claimed_by(&mut conn, "API-1-orders-build", Kind::Build, "API-1", "");
    assert_eq!(build, Claim::Placed(sid("API-1-orders-build")));
    let local = claimed_by(&mut conn, "API-1-orders-local", Kind::Local, "API-1", "");
    assert_eq!(local, Claim::Placed(sid("API-1-orders-local")));
    let again = claimed_by(&mut conn, "API-1-orders-local-2", Kind::Local, "API-1", "");
    assert_eq!(again, Claim::Has(sid("API-1-orders-local")));
    let other = claimed_by(&mut conn, "API-1-orders-plan", Kind::Plan, "API-1", "");
    assert_eq!(other, Claim::Has(sid("API-1-orders-build")));
}

#[test]
fn pre_change_sqlite_rows_read_every_session_key_shape() {
    let conn = memory();
    for (id, raw_key, kind, state) in [
        ("s-ticket", "PRJ-1", "plan", "working"),
        ("s-part", "PRJ-1@orders", "build", "ended"),
        ("s-pr", "orders#12", "review", "working"),
        ("s-chat", "chat-1", "chat", "working"),
        ("s-empty", "", "check", "ended"),
    ] {
        conn.write(|tx| tx.exec(
            "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state, folder, began)
             VALUES (?1, ?2, ?3, '', ?2, ?1, '', 1, ?4, '', 1)",
            params![id, kind, raw_key, state],
        ))
        .unwrap();
        let loaded = Record::get(&conn, &sid(id)).unwrap().unwrap();
        assert_eq!(loaded.key, SessionKey::parse(raw_key));
    }
    let tk: prw_types::TicketKey = "PRJ-1".parse().unwrap();
    assert_eq!(
        Record::of_ticket(&conn, &tk).unwrap().unwrap().id.as_str(),
        "s-ticket"
    );
    assert_eq!(
        Record::story_of(&conn, &tk).unwrap().unwrap().id.as_str(),
        "s-ticket"
    );
}

#[test]
fn pre_change_sqlite_rows_read_conversation_id_and_empty_as_none() {
    let conn = memory();
    let uuid = "550e8400-e29b-41d4-a716-446655440000";
    for (id, raw_claude) in [("s-uuid", uuid), ("s-conv", "conv-abc"), ("s-none", "")] {
        conn.write(|tx| tx.exec(
            "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state, folder, began)
             VALUES (?1, 'review', '', 'orders#1', 'review', ?1, ?2, 1, 'working', '', 1)",
            params![id, raw_claude],
        ))
        .unwrap();
    }
    let rec_uuid = Record::get(&conn, &sid("s-uuid")).unwrap().unwrap();
    let rec_conv = Record::get(&conn, &sid("s-conv")).unwrap().unwrap();
    let rec_none = Record::get(&conn, &sid("s-none")).unwrap().unwrap();
    assert_eq!(
        rec_uuid
            .conversation
            .as_ref()
            .map(prw_types::ConversationId::as_str),
        Some(uuid)
    );
    assert_eq!(
        rec_conv
            .conversation
            .as_ref()
            .map(prw_types::ConversationId::as_str),
        Some("conv-abc")
    );
    assert_eq!(rec_none.conversation, None);
}

#[test]
fn pre_change_sqlite_rows_read_session_id_host_and_continued_from() {
    let conn = memory();
    for (id, host, continued) in [("s-full", "s-full-host", "s-prior"), ("s-empty", "", "")] {
        conn.write(|tx| tx.exec(
            "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state, folder, began, continued_from)
             VALUES (?1, 'review', '', 'orders#1', 'review', ?2, '', 1, 'working', '', 1, ?3)",
            params![id, host, continued],
        ))
        .unwrap();
    }
    let full = Record::get(&conn, &"s-full".parse().unwrap())
        .unwrap()
        .unwrap();
    assert_eq!(full.id.as_str(), "s-full");
    assert_eq!(
        full.host.as_ref().map(prw_types::SessionId::as_str),
        Some("s-full-host")
    );
    assert_eq!(
        full.continued_from
            .as_ref()
            .map(prw_types::SessionId::as_str),
        Some("s-prior")
    );
    let empty = Record::get(&conn, &"s-empty".parse().unwrap())
        .unwrap()
        .unwrap();
    assert_eq!(empty.id.as_str(), "s-empty");
    assert_eq!(empty.host, None);
    assert_eq!(empty.continued_from, None);
}
