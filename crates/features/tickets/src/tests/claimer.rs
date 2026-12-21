use super::*;
use std::sync::Arc;

fn claim(holder: Holder) -> Claim {
    Claim {
        holder,
        at: "2026-11-19T14:02:00Z".into(),
    }
}

fn session(name: &str, busy: bool) -> Listed {
    Listed {
        pid: 1,
        session: "s".into(),
        name: name.into(),
        folder: "/work".into(),
        busy,
        waiting: false,
        socket: String::new(),
        started: 0,
        updated: 4000,
    }
}

fn row(claim: &Claim, records: &[Record], running: &[Listed]) -> String {
    Claimer {
        key: "ABC-101",
        claim,
        records,
        running,
    }
    .row()
}

#[test]
fn the_row_names_the_session_working_or_idle() {
    let claim = claim(Holder::Session("ORD-734-orders".into()));
    let busy = [session("ORD-734-orders", true)];
    let idle = [session("ORD-734-orders", false)];
    assert_eq!(
        row(&claim, &[], &busy),
        "Claimed by ORD-734-orders · working"
    );
    assert_eq!(row(&claim, &[], &idle), "Claimed by ORD-734-orders · idle");
    assert_eq!(
        row(&claim, &[], &[session("another", true)]),
        "Claimed by ORD-734-orders · not running"
    );
}

#[test]
fn a_session_of_pr_watch_that_has_not_ended_is_working() {
    let claim = claim(Holder::Session("ORD-734-orders".into()));
    let record = |state: &str| Record {
        state: state.into(),
        ..Record::new("ORD-734-orders".parse().unwrap())
    };
    assert_eq!(
        row(&claim, &[record("working")], &[]),
        "Claimed by ORD-734-orders · working"
    );
    for waits in ["idle", "waits_for_approval", "starting"] {
        assert_eq!(
            row(&claim, &[record(waits)], &[]),
            "Claimed by ORD-734-orders · idle",
            "{waits} is not working"
        );
    }
    assert_eq!(
        row(&claim, &[record("ended")], &[]),
        "Claimed by ORD-734-orders · not running"
    );
}

#[test]
fn an_unnamed_session_is_named_without_a_state() {
    let claim = claim(Holder::Session(Owner::UNNAMED.into()));
    assert_eq!(
        row(&claim, &[], &[session("", true), session("", false)]),
        "Claimed by an unnamed session"
    );
}

#[test]
fn a_tool_and_a_terminal_are_named_without_a_state() {
    assert_eq!(
        row(&claim(Holder::Tool("the board".into())), &[], &[]),
        "Claimed by the board"
    );
    assert_eq!(
        row(&claim(Holder::Terminal), &[], &[]),
        "Claimed by a terminal"
    );
}

#[test]
fn start_in_my_session_names_its_record() {
    let claim = claim(Holder::Session(mysession::BY.into()));
    let mine = |id: &str, key: &str, began: i64| Record {
        kind: Kind::Mine,
        key: prw_sessions::SessionKey::parse(key),
        began,
        state: "working".into(),
        ..Record::new(id.parse().unwrap())
    };
    let records = [
        mine("old-session", "ABC-101", 1),
        mine("new-session", "ABC-101", 2),
        mine("other-ticket", "ABC-202", 3),
    ];
    assert_eq!(
        row(&claim, &records, &[]),
        "Claimed by new-session · working"
    );
    assert_eq!(
        row(&claim, &[], &[]),
        "Claimed by Start in my session · not running",
        "no record yet: the word stands"
    );
}

#[test]
fn card_claim_words_working_idle_and_story_claim() {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let dir = std::env::temp_dir().join(format!("prw-claimer-card-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let claude = dir.join("claude");
    std::fs::create_dir_all(claude.join("sessions")).unwrap();
    std::env::set_var("CLAUDE_CONFIG_DIR", &claude);
    let since = clock::parse("2026-11-23T01:22:00Z").unwrap();

    let mut conn = prw_store::store::open(std::path::Path::new(":memory:")).unwrap();
    let put_claim = |conn: &prw_store::store::Db, key: &str, holder: Holder| {
        prw_store::keep::Keep::on(conn)
            .note_put(claimed::NOTE, key, &claim(holder).note().to_string())
            .unwrap();
    };
    claimed::Claims(&conn)
        .keep_read(Arc::new(serde_json::json!({
            "rows": [{
                "key": "ABC-102",
                "subtask": true,
                "parent": {"key": "ABC-100", "title": "Epic"}
            }]
        })))
        .unwrap();

    put_claim(&conn, "ABC-100", Holder::Session("ORD-734-orders".into()));
    let not_running = Claimer::card_of(&conn, "ABC-102").unwrap();
    assert_eq!(not_running["key"], "ABC-100");
    assert_eq!(not_running["name"], "ORD-734-orders");
    assert_eq!(
        not_running["line"],
        "Claimed by ORD-734-orders · not running"
    );
    assert_eq!(not_running["closed"], "claimed by ORD-734-orders");
    assert_eq!(
        not_running["hover"],
        "Claimed by ORD-734-orders. Claim hands it to PR Watch."
    );

    let record = Record {
        kind: Kind::Mine,
        key: prw_sessions::SessionKey::parse("ABC-100"),
        state: "working".into(),
        since,
        ..Record::new("ORD-734-orders".parse().unwrap())
    };
    Record::claim(&mut conn, &record, false).unwrap();
    conn.write(|tx| {
        tx.exec(
            "UPDATE sessions SET state = 'working', since = ?1 WHERE id = 'ORD-734-orders'",
            [since],
        )
    })
    .unwrap();
    assert_eq!(
        Claimer::card_of(&conn, "ABC-102").unwrap()["line"],
        "Claimed by ORD-734-orders · working since 01:22"
    );

    conn.write(|tx| {
        tx.exec(
            "UPDATE sessions SET state = 'idle' WHERE id = 'ORD-734-orders'",
            [],
        )
    })
    .unwrap();
    assert_eq!(
        Claimer::card_of(&conn, "ABC-102").unwrap()["line"],
        "Claimed by ORD-734-orders · idle since 01:22"
    );

    put_claim(
        &conn,
        "ABC-103",
        Holder::Own {
            by: "me".into(),
            why: "by hand".into(),
        },
    );
    assert_eq!(Claimer::card_of(&conn, "ABC-103"), None);

    std::env::remove_var("PRW_ZONE_OFFSET_MINUTES");
    let _ = std::fs::remove_dir_all(dir);
}
