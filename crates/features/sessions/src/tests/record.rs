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
        "API-8120-orders-ticket-chat",
        Kind::Chat,
        "API-8120",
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
        Claim::Placed(sid("API-8120-orders-ticket-chat"))
    );
    assert_eq!(pr_chat, Claim::Placed(sid("orders-186-pr-chat")));

    assert_eq!(
        claimed_by(
            &mut conn,
            "API-8120-orders-plan",
            Kind::Plan,
            "API-8120",
            ""
        ),
        Claim::Placed(sid("API-8120-orders-plan"))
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

    for id in ["orders-186-fix", "API-8120-orders-plan"] {
        Record::set_state(&mut conn, &sid(id), Session::Ended).unwrap();
    }
    assert!(Record::worker_of_pr(&conn, "orders#186").unwrap().is_none());
    assert!(Record::of_pr(&conn, "orders#186").unwrap().is_none());
    assert!(Record::of_word(&conn, "API-8120").unwrap().is_none());
    assert!(Record::story_of(&conn, &"API-8120".parse().unwrap())
        .unwrap()
        .is_none());
}

#[test]
fn a_stopped_chat_takes_up_only_its_own_session_never_another_chats_on_the_card() {
    let mut conn = memory();
    let chat = |id: &str, since: i64| Record {
        kind: Kind::Chat,
        key: SessionKey::parse("API-8120"),
        since,
        state: "starting".into(),
        ..Record::new(id.parse().unwrap())
    };
    let (older, newer) = ("API-8120-ticket-chat", "API-8120-ticket-chat-2");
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
        Record::claim_chat(&mut conn, &chat("API-8120-ticket-chat-3", 4), None).unwrap(),
        Claim::Placed("API-8120-ticket-chat-3".parse().unwrap()),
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
        key: SessionKey::parse("API-8120"),
        since,
        state: "starting".into(),
        ..Record::new("API-8120-orders-ticket-chat".parse().unwrap())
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
        Claim::Placed("API-8120-orders-ticket-chat".parse().unwrap()),
        "a chat with no session of its own is named by its job"
    );
    Record::set_state(
        &mut conn,
        &"API-8120-orders-ticket-chat".parse().unwrap(),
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
        Claim::Placed("API-8120-orders-ticket-chat-2".parse().unwrap()),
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

fn put(conn: &mut Db, id: &str, kind: Kind, key: &str, pr: &str, state: &str, began: i64) {
    conn.write(|tx| {
        tx.exec(
            "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state, folder, began, pass)
             VALUES (?1, ?2, ?3, ?4, '', ?1, '', ?5, ?6, '', ?5, '')",
            params![id, kind, key, pr, began, state],
        )?;
        Ok::<(), prw_store::store::SqlError>(())
    })
    .unwrap();
}

fn damage(conn: &mut Db, id: &str) {
    conn.write(|tx| tx.exec("UPDATE sessions SET cli = 'unread' WHERE id = ?1", [id]))
        .unwrap();
}

fn mixed() -> Db {
    let mut conn = memory();
    let keys = ["PRJ-4", "PRJ-4@orders", "PRJ-5", ""];
    let mut at = 0;
    for kind in Kind::ALL {
        for (round, key) in keys.iter().enumerate() {
            for state in ["ended", "working"] {
                at += 1;
                let id = format!("{}-{round}-{state}-{at}", kind.word());
                let pr = if key.is_empty() { "orders#1" } else { "" };
                put(&mut conn, &id, kind, key, pr, state, 100 + at / 3);
            }
        }
    }
    put(
        &mut conn,
        "solve-b",
        Kind::Conflict,
        "",
        "orders#2",
        "working",
        500,
    );
    put(
        &mut conn,
        "solve-a",
        Kind::Conflict,
        "",
        "orders#2",
        "working",
        500,
    );
    put(
        &mut conn,
        "solve-c",
        Kind::Conflict,
        "",
        "orders#3",
        "working",
        400,
    );
    put(&mut conn, "same-a", Kind::Plan, "PRJ-6", "", "ended", 700);
    put(&mut conn, "same-b", Kind::Plan, "PRJ-6", "", "ended", 700);
    put(&mut conn, "same-c", Kind::Build, "PRJ-7", "", "ended", 700);
    put(&mut conn, "same-d", Kind::Build, "PRJ-7", "", "ended", 700);
    conn
}

const KEYS: [&str; 7] = [
    "PRJ-4",
    "PRJ-4@orders",
    "PRJ-5",
    "PRJ-6",
    "PRJ-7",
    "PRJ-9",
    "",
];

#[test]
fn the_last_session_on_a_ticket_is_what_the_filter_over_all_rows_picked() {
    let conn = mixed();
    let all = Record::all(&conn).unwrap();
    for key in KEYS {
        let wanted = all
            .iter()
            .filter(|one| one.key.to_string() == key && one.kind.on_ticket())
            .max_by_key(|one| (one.kind == Kind::Build, one.began));
        assert_eq!(
            Record::last_on_ticket(&conn, key).unwrap().read.as_ref(),
            wanted,
            "{key}"
        );
    }
}

#[test]
fn a_session_that_cannot_be_read_fails_only_its_own_tickets_last_session() {
    let mut conn = memory();
    put(&mut conn, "bad", Kind::Build, "PRJ-1", "", "ended", 100);
    put(&mut conn, "good", Kind::Build, "PRJ-2", "", "ended", 200);
    damage(&mut conn, "bad");
    let each_ticket_answers_for_itself = || {
        let last = |key| Record::last_on_ticket(&conn, key).unwrap().or_unread();
        assert_eq!(last("PRJ-2").unwrap().unwrap().id.as_str(), "good");
        assert!(last("PRJ-1").is_err());
    };
    each_ticket_answers_for_itself();
    conn.read_step(each_ticket_answers_for_itself);
}

fn read_and_lost(conn: &Db, key: &str) -> (Option<String>, usize) {
    let last = Record::last_on_ticket(conn, key).unwrap();
    (last.read.map(|one| one.id.to_string()), last.lost.len())
}

#[test]
fn an_ended_session_that_cannot_be_read_is_passed_over_once_in_the_log_for_the_one_before_it() {
    let mut conn = memory();
    put(&mut conn, "first", Kind::Plan, "PRJ-1", "", "ended", 100);
    put(&mut conn, "newest", Kind::Plan, "PRJ-1", "", "ended", 200);
    damage(&mut conn, "newest");

    let ((), said) = prw_core::log::captured(|| {
        let passed_over = || {
            assert_eq!(read_and_lost(&conn, "PRJ-1"), (Some("first".into()), 1));
        };
        passed_over();
        conn.read_step(passed_over);
    });

    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        said[0].contains("session newest could not be read: "),
        "{said:?}"
    );
}

#[test]
fn a_start_goes_on_in_the_last_ended_session_that_can_be_read_or_in_a_new_one() {
    let mut conn = memory();
    put(&mut conn, "first", Kind::Plan, "PRJ-1", "", "ended", 100);
    put(&mut conn, "newest", Kind::Plan, "PRJ-1", "", "ended", 200);
    put(&mut conn, "only", Kind::Plan, "PRJ-2", "", "ended", 100);
    damage(&mut conn, "newest");
    damage(&mut conn, "only");
    let mut claim = |id: &str, key: &str| {
        let wanted = Record {
            kind: Kind::Plan,
            key: SessionKey::parse(key),
            ..Record::new(sid(id))
        };
        Record::claim(&mut conn, &wanted, true).unwrap()
    };

    assert_eq!(claim("newest", "PRJ-1"), Claim::Resumed(sid("first")));
    assert_eq!(claim("only", "PRJ-2"), Claim::Placed(sid("only-2")));
}

#[test]
fn a_running_session_that_cannot_be_read_is_never_passed_over() {
    let mut conn = memory();
    put(&mut conn, "first", Kind::Plan, "PRJ-1", "", "ended", 100);
    put(&mut conn, "runs", Kind::Plan, "PRJ-1", "", "working", 200);
    damage(&mut conn, "runs");

    assert!(Record::last_on_ticket(&conn, "PRJ-1").is_err());
}

#[test]
fn a_session_begun_after_the_one_that_cannot_be_read_takes_its_place() {
    let mut conn = memory();
    put(&mut conn, "lost", Kind::Build, "PRJ-1", "", "ended", 100);
    put(&mut conn, "new", Kind::Plan, "PRJ-1", "", "ended", 200);
    damage(&mut conn, "lost");

    let last = Record::last_on_ticket(&conn, "PRJ-1").unwrap();

    assert_eq!(last.or_unread().unwrap().unwrap().id.as_str(), "new");
}

#[test]
fn an_ended_session_whose_kind_cannot_be_read_is_lost_but_stops_no_word_to_the_ticket() {
    let mut conn = memory();
    put(&mut conn, "lost", Kind::Plan, "PRJ-1", "", "ended", 100);
    conn.write(|tx| tx.exec("UPDATE sessions SET kind = 'unread'", []))
        .unwrap();

    assert_eq!(read_and_lost(&conn, "PRJ-1"), (None, 1));
    let last = Record::last_on_ticket(&conn, "PRJ-1").unwrap();
    assert_eq!(last.or_unread().unwrap(), None);
}

#[test]
fn a_lost_session_from_before_the_ticket_was_reopened_does_not_count() {
    let mut conn = memory();
    put(&mut conn, "lost", Kind::Plan, "PRJ-1", "", "ended", 100);
    damage(&mut conn, "lost");

    let last = Record::last_on_ticket_since(&conn, "PRJ-1", Some(150)).unwrap();

    assert_eq!(last.or_unread().unwrap(), None);
}

#[test]
fn a_session_that_cannot_be_read_fails_only_its_own_prs_worker() {
    let mut conn = memory();
    put(&mut conn, "bad", Kind::Fix, "", "orders#1", "working", 100);
    put(&mut conn, "good", Kind::Fix, "", "orders#2", "working", 200);
    damage(&mut conn, "bad");
    let each_pr_answers_for_itself = || {
        let good = Record::worker_of_pr(&conn, "orders#2").unwrap().unwrap();
        assert_eq!(good.id.as_str(), "good");
        assert!(Record::worker_of_pr(&conn, "orders#1").is_err());
    };
    each_pr_answers_for_itself();
    conn.read_step(each_pr_answers_for_itself);
}

#[test]
fn a_pr_with_two_live_workers_names_the_same_one_in_a_read_step_and_outside_one() {
    let mut conn = memory();
    put(
        &mut conn,
        "second",
        Kind::Fix,
        "",
        "orders#1",
        "working",
        100,
    );
    put(
        &mut conn,
        "first",
        Kind::Fix,
        "",
        "orders#1",
        "working",
        100,
    );
    let worker = || Record::worker_of_pr(&conn, "orders#1").unwrap().unwrap().id;
    assert_eq!(worker(), sid("first"));
    assert_eq!(conn.read_step(worker), sid("first"));
}

#[test]
fn the_last_build_on_a_ticket_is_what_the_filter_over_all_rows_picked() {
    let conn = mixed();
    let all = Record::all(&conn).unwrap();
    for key in KEYS {
        let wanted = all
            .iter()
            .filter(|one| one.key.to_string() == key && one.kind == Kind::Build)
            .max_by_key(|one| one.began);
        assert_eq!(
            Record::last_build_on_ticket_since(&conn, key, None)
                .unwrap()
                .as_ref(),
            wanted,
            "{key}"
        );
    }
}

#[test]
fn a_ticket_has_a_session_when_a_plan_a_build_or_a_mine_row_names_it() {
    let conn = mixed();
    let all = Record::all(&conn).unwrap();
    for key in KEYS {
        let wanted = all.iter().any(|one| {
            one.key.to_string() == key && matches!(one.kind, Kind::Plan | Kind::Build | Kind::Mine)
        });
        assert_eq!(
            Record::has_ticket_session(&conn, key).unwrap(),
            wanted,
            "{key}"
        );
    }
    let mut local = memory();
    put(
        &mut local,
        "only-local",
        Kind::Local,
        "PRJ-1",
        "",
        "working",
        1,
    );
    assert!(!Record::has_ticket_session(&local, "PRJ-1").unwrap());
}

#[test]
fn the_solving_sessions_are_the_live_conflict_rows_of_a_pr_in_the_order_of_all_rows() {
    let conn = mixed();
    let wanted: Vec<Record> = Record::all(&conn)
        .unwrap()
        .into_iter()
        .filter(Record::is_solving)
        .collect();
    assert!(wanted.len() > 3);
    assert_eq!(Record::solving(&conn).unwrap(), wanted);
}

#[test]
fn a_watch_session_looking_at_a_ticket_does_not_hold_it() {
    let mut conn = memory();
    let on = |id: &str, kind: Kind| Record {
        kind,
        key: SessionKey::parse("PRJ-1"),
        state: "starting".into(),
        ..Record::new(sid(id))
    };
    Record::claim(&mut conn, &on("PRJ-1-watch", Kind::Watch), false).unwrap();

    let build = Record::claim(&mut conn, &on("PRJ-1-orders-build", Kind::Build), false).unwrap();
    assert_eq!(build, Claim::Placed(sid("PRJ-1-orders-build")));

    let second_watch = Record::claim(&mut conn, &on("PRJ-1-watch-2", Kind::Watch), false).unwrap();
    assert_eq!(second_watch, Claim::Has(sid("PRJ-1-watch")));

    let mut conn2 = memory();
    Record::claim(&mut conn2, &on("PRJ-1-orders-build", Kind::Build), false).unwrap();
    let watch_beside_build =
        Record::claim(&mut conn2, &on("PRJ-1-watch", Kind::Watch), false).unwrap();
    assert_eq!(watch_beside_build, Claim::Placed(sid("PRJ-1-watch")));
}

#[test]
fn restart_clears_last_run_fields_and_keeps_restarted_and_first_prompt() {
    let mut conn = memory();
    let id = sid("PRJ-2-orders-fix");
    let wanted = Record {
        kind: Kind::Fix,
        pr: "orders#2".into(),
        state: "starting".into(),
        began: 10,
        ..Record::new(id.clone())
    };
    Record::claim(&mut conn, &wanted, false).unwrap();
    Record::set_first(&mut conn, &id, "keep me").unwrap();
    let dirty = Change {
        state: Some(Session::Working),
        event: "tool",
        now: Some("editing"),
        tool: Some("Edit"),
        restarted: Some(true),
        ..Change::default()
    };
    Record::change(&mut conn, &id, &dirty, 50).unwrap();
    Record::set_line(
        &mut conn,
        &id,
        &Line {
            doing: "reading".into(),
            waits: "reply".into(),
            on: "user".into(),
            at: 60,
        },
    )
    .unwrap();
    Record::end_as(&mut conn, &id, "old reason").unwrap();

    assert_eq!(
        Record::restart(&mut conn, &id, 200).unwrap(),
        Restarted::Claimed
    );

    let after = Record::get(&conn, &id).unwrap().unwrap();
    assert_eq!(after.state, "starting");
    assert_eq!(after.began, 200);
    assert_eq!(after.event, "");
    assert_eq!(after.event_at, 0);
    assert_eq!(after.now, "");
    assert_eq!(after.tool, "");
    assert_eq!(after.tool_at, 0);
    assert_eq!(after.line, Line::default());
    assert_eq!(after.ended_why, "");
    assert!(after.restarted);
    assert_eq!(after.first, "keep me");
}

#[test]
fn restarting_an_ended_record_twice_claims_only_once() {
    let mut conn = memory();
    let id = sid("PRJ-3-orders-fix");
    let wanted = Record {
        kind: Kind::Fix,
        pr: "orders#3".into(),
        state: "starting".into(),
        began: 10,
        ..Record::new(id.clone())
    };
    Record::claim(&mut conn, &wanted, false).unwrap();
    Record::set_state(&mut conn, &id, Session::Ended).unwrap();

    assert_eq!(
        Record::restart(&mut conn, &id, 100).unwrap(),
        Restarted::Claimed
    );
    assert_eq!(
        Record::restart(&mut conn, &id, 200).unwrap(),
        Restarted::RunsAlready
    );
}

#[test]
fn claim_ignores_live_holder_named_in_continued_from() {
    let mut conn = memory();
    let prior = Record {
        kind: Kind::Build,
        key: SessionKey::parse("PRJ-12"),
        state: "starting".into(),
        ..Record::new(sid("PRJ-12-build"))
    };
    assert_eq!(
        Record::claim(&mut conn, &prior, false).unwrap(),
        Claim::Placed(prior.id.clone())
    );
    Record::set_state(&mut conn, &prior.id, Session::Working).unwrap();

    let unrelated = Record {
        kind: Kind::Build,
        key: SessionKey::parse("PRJ-12"),
        state: "starting".into(),
        ..Record::new(sid("PRJ-12-build-other"))
    };
    assert_eq!(
        Record::claim(&mut conn, &unrelated, false).unwrap(),
        Claim::Has(prior.id.clone())
    );

    let continuation = Record {
        kind: Kind::Build,
        key: SessionKey::parse("PRJ-12"),
        state: "starting".into(),
        continued_from: Some(prior.id.clone()),
        ..Record::new(sid("PRJ-12-build-agy"))
    };
    assert_eq!(
        Record::claim(&mut conn, &continuation, false).unwrap(),
        Claim::Placed(continuation.id.clone())
    );
}

#[test]
fn a_live_row_that_cannot_be_read_is_named_beside_the_good_ones() {
    let mut conn = memory();
    put(
        &mut conn,
        "good",
        Kind::Review,
        "",
        "orders#1",
        "working",
        100,
    );
    put(
        &mut conn,
        "bad",
        Kind::Review,
        "",
        "orders#2",
        "working",
        200,
    );
    put(
        &mut conn,
        "over",
        Kind::Review,
        "",
        "orders#3",
        "ended",
        300,
    );
    conn.write(|tx| tx.exec("UPDATE sessions SET kind = 'unread' WHERE id != 'good'", []))
        .unwrap();

    assert!(Record::live(&conn).is_err());

    let rows = Record::live_rows(&conn).unwrap();
    let good: Vec<&str> = rows
        .iter()
        .flatten()
        .map(|session| session.id.as_str())
        .collect();
    let unread: Vec<&UnreadRow> = rows.iter().filter_map(|row| row.as_ref().err()).collect();
    assert_eq!(good, ["good"]);
    assert_eq!(unread.len(), 1);
    assert_eq!(unread[0].id, "bad");
    assert_eq!(unread[0].pr, "orders#2");
    assert!(
        unread[0].why.to_string().contains("unread"),
        "{}",
        unread[0].why
    );
}

#[test]
fn an_unreadable_row_is_said_with_its_pr_or_by_its_session_alone() {
    let mut conn = memory();
    put(
        &mut conn,
        "of-pr",
        Kind::Review,
        "",
        "orders#2",
        "working",
        1,
    );
    put(
        &mut conn,
        "of-ticket",
        Kind::Plan,
        "PRJ-4",
        "",
        "working",
        2,
    );
    conn.write(|tx| tx.exec("UPDATE sessions SET kind = 'unread'", []))
        .unwrap();
    let said: Vec<String> = Record::live_rows(&conn)
        .unwrap()
        .iter()
        .filter_map(|row| row.as_ref().err().map(UnreadRow::to_string))
        .collect();
    assert_eq!(said.len(), 2);
    assert!(
        said[0].starts_with("orders#2: its session of-pr could not be read: "),
        "{said:?}"
    );
    assert!(
        said[1].starts_with("session of-ticket could not be read: "),
        "{said:?}"
    );
}

#[test]
fn an_unreadable_row_may_work_on_its_own_ticket_unless_its_kind_works_on_no_ticket() {
    let mut conn = memory();
    put(&mut conn, "plan", Kind::Plan, "PRJ-4", "", "working", 1);
    put(&mut conn, "unknown", Kind::Plan, "PRJ-5", "", "working", 2);
    put(&mut conn, "chat", Kind::Chat, "PRJ-6", "", "working", 3);
    damage(&mut conn, "plan");
    damage(&mut conn, "chat");
    conn.write(|tx| {
        tx.exec(
            "UPDATE sessions SET kind = 'unread' WHERE id = 'unknown'",
            [],
        )
    })
    .unwrap();

    let rows = Record::live_rows(&conn).unwrap();
    let held = |key: &str| {
        rows.iter()
            .filter_map(|row| row.as_ref().err())
            .any(|row| row.may_work_on(key))
    };

    assert!(held("PRJ-4"));
    assert!(held("PRJ-5"));
    assert!(!held("PRJ-6"), "a chat works on no ticket");
    assert!(!held("PRJ-7"));
}

#[test]
fn a_damaged_ended_row_is_no_live_session_and_a_damaged_live_one_ends_by_its_id() {
    let mut conn = memory();
    put(&mut conn, "over", Kind::Chat, "", "", "ended", 1);
    put(&mut conn, "runs", Kind::Chat, "", "", "working", 2);
    let (over, runs): (SessionId, SessionId) = ("over".parse().unwrap(), "runs".parse().unwrap());
    assert_eq!(
        Record::get_live(&conn, &runs).unwrap().unwrap().unwrap().id,
        runs
    );
    damage(&mut conn, "over");
    damage(&mut conn, "runs");

    assert!(Record::get_live(&conn, &over).unwrap().is_none());
    let damaged = Record::get_live(&conn, &runs).unwrap().unwrap();
    let damaged = damaged.unwrap_err();
    assert_eq!(damaged.id, "runs");
    assert!(damaged.end(&mut conn).unwrap());

    assert!(Record::get_live(&conn, &runs).unwrap().is_none());
    assert!(!damaged.end(&mut conn).unwrap(), "it had ended already");
}

#[test]
fn a_damaged_row_whose_host_or_start_changed_since_the_read_is_not_ended() {
    let mut conn = memory();
    put(&mut conn, "runs", Kind::Chat, "", "", "working", 2);
    damage(&mut conn, "runs");
    let runs: SessionId = "runs".parse().unwrap();
    let seen = |conn: &Db| Record::get_live(conn, &runs).unwrap().unwrap().unwrap_err();
    for changed in ["host = 'runs-2'", "began = began + 60"] {
        let before = seen(&conn);
        conn.write(|tx| tx.exec(&format!("UPDATE sessions SET {changed}"), []))
            .unwrap();

        assert!(!before.end(&mut conn).unwrap(), "{changed}");
        assert_eq!(seen(&conn).id, "runs", "{changed}");
    }
    conn.write(|tx| tx.exec("UPDATE sessions SET host = x'ff', began = 'soon'", []))
        .unwrap();
    assert!(
        seen(&conn).end(&mut conn).unwrap(),
        "a row nobody changed ends by its id also when neither can be read"
    );
}

#[test]
fn the_host_of_an_ended_chat_is_found_though_its_row_is_damaged() {
    let mut conn = memory();
    for (id, kind, state) in [
        ("chat", Kind::Chat, "ended"),
        ("runs", Kind::Chat, "working"),
        ("review", Kind::Review, "ended"),
    ] {
        put(&mut conn, id, kind, "", "", state, 1);
        conn.write(|tx| {
            tx.exec(
                "UPDATE sessions SET host = 'h', job = kind WHERE id = ?1",
                [id],
            )
        })
        .unwrap();
        conn.write(|tx| {
            tx.exec(
                "UPDATE sessions SET kind = 'unread', cli = 'unread' WHERE id = ?1",
                [id],
            )
        })
        .unwrap();
    }
    let host_of = |id: &str| {
        Hosted::ended_chat(&conn, &id.parse().unwrap())
            .unwrap()
            .map(|ended| ended.host.unwrap().to_string())
    };

    assert_eq!(host_of("chat").as_deref(), Some("h"));
    assert_eq!(host_of("runs"), None);
    assert_eq!(host_of("review"), None);
}

#[test]
fn all_but_lost_leaves_out_a_damaged_row_only_when_it_is_known_to_have_ended() {
    let set = |conn: &Db, id: &str, column: &str, value: &str| {
        conn.write(|tx| {
            tx.exec(
                &format!("UPDATE sessions SET {column} = {value} WHERE id = ?1"),
                [id],
            )
        })
        .unwrap();
    };
    let mut conn = memory();
    put(&mut conn, "good", Kind::Fix, "", "orders#1", "working", 1);
    put(&mut conn, "over", Kind::Fix, "", "orders#2", "ended", 2);
    put(&mut conn, "lost", Kind::Fix, "", "orders#3", "ended", 3);
    set(&conn, "lost", "kind", "'unread'");
    Loads::reset();

    let (ours, said) = log::captured(|| Record::all_but_lost(&conn).unwrap());
    let ids: Vec<&str> = ours.read.iter().map(|one| one.id.as_str()).collect();
    assert_eq!(ids, ["over", "good"]);
    let lost: Vec<&str> = ours.lost.iter().map(|row| row.id.as_str()).collect();
    assert_eq!(lost, ["lost"]);
    assert_eq!(Loads::count(Load::Sessions), 1);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        said[0].starts_with("orders#3: its session lost could not be read: "),
        "{said:?}"
    );
    let (_, said) = log::captured(|| Record::all_but_lost(&conn).unwrap());
    assert!(said.is_empty(), "told once: {said:?}");

    set(&conn, "lost", "state", "x'ff'");
    assert!(
        Record::all_but_lost(&conn).is_err(),
        "a state that cannot be read may be a session that runs"
    );
    set(&conn, "lost", "state", "'working'");
    assert!(Record::all_but_lost(&conn).is_err(), "it runs");
}

#[test]
fn claim_resuming_ended_agy_row_in_different_folder_clears_conversation_while_claude_keeps_it() {
    let mut conn = memory();
    let agy_conv: ConversationId = "conv-agy-folder".parse().unwrap();
    let agy_wanted = Record {
        kind: Kind::Build,
        key: SessionKey::parse("PRJ-51"),
        cli: Cli::Agy,
        folder: "/work/ops-PRJ-51".into(),
        conversation: Some(agy_conv.clone()),
        ..Record::new(sid("PRJ-51-ops-build"))
    };
    assert_eq!(
        Record::claim(&mut conn, &agy_wanted, true).unwrap(),
        Claim::Placed(agy_wanted.id.clone())
    );
    Record::set_state(&mut conn, &agy_wanted.id, Session::Ended).unwrap();

    let agy_same = Record {
        folder: "/work/ops-PRJ-51".into(),
        conversation: None,
        ..agy_wanted.clone()
    };
    assert_eq!(
        Record::claim(&mut conn, &agy_same, true).unwrap(),
        Claim::Resumed(agy_wanted.id.clone())
    );
    assert_eq!(
        Record::get(&conn, &agy_wanted.id)
            .unwrap()
            .unwrap()
            .conversation,
        Some(agy_conv)
    );
    Record::set_state(&mut conn, &agy_wanted.id, Session::Ended).unwrap();

    let agy_moved = Record {
        folder: "/work/gitops-PRJ-51".into(),
        conversation: None,
        ..agy_wanted.clone()
    };
    assert_eq!(
        Record::claim(&mut conn, &agy_moved, true).unwrap(),
        Claim::Resumed(agy_wanted.id.clone())
    );
    let kept_agy = Record::get(&conn, &agy_wanted.id).unwrap().unwrap();
    assert_eq!(kept_agy.folder, "/work/gitops-PRJ-51");
    assert_eq!(kept_agy.conversation, None);

    let claude_conv: ConversationId = "uuid-claude-folder".parse().unwrap();
    let claude_wanted = Record {
        kind: Kind::Build,
        key: SessionKey::parse("PRJ-52"),
        cli: Cli::Claude,
        folder: "/work/ops-PRJ-52".into(),
        conversation: Some(claude_conv.clone()),
        ..Record::new(sid("PRJ-52-ops-build"))
    };
    assert_eq!(
        Record::claim(&mut conn, &claude_wanted, true).unwrap(),
        Claim::Placed(claude_wanted.id.clone())
    );
    Record::set_state(&mut conn, &claude_wanted.id, Session::Ended).unwrap();

    let claude_moved = Record {
        folder: "/work/gitops-PRJ-52".into(),
        conversation: "uuid-claude-new".parse().ok(),
        ..claude_wanted.clone()
    };
    assert_eq!(
        Record::claim(&mut conn, &claude_moved, true).unwrap(),
        Claim::Resumed(claude_wanted.id.clone())
    );
    let kept_claude = Record::get(&conn, &claude_wanted.id).unwrap().unwrap();
    assert_eq!(kept_claude.folder, "/work/gitops-PRJ-52");
    assert_eq!(kept_claude.conversation, Some(claude_conv));
}
