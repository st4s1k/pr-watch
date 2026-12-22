use super::*;
use prw_core::session::Kind;
use prw_pr::engine::PR;
use prw_pr::picture::Picture;
use prw_sessions::record::Record;
use prw_store::keep;
use prw_store::store;
use prw_types::claim::{Claim, Holder};

fn put_claim(conn: &Db, key: &str, holder: Holder) {
    let claim = Claim {
        holder,
        at: "2026-11-23T01:00:00Z".into(),
    };
    keep::Keep::on(conn)
        .note_put(claimed::NOTE, key, &claim.note().to_string())
        .unwrap();
}

fn put_pr(conn: &Db, pr_key: &str, ticket: &str, merged: bool) {
    let pic = Picture {
        mine: true,
        ticket: ticket.parse().ok(),
        merged,
        closed: merged,
        ..Picture::default()
    };
    keep::Keep::on(conn)
        .put_picture(PR, pr_key, 1000, &serde_json::to_string(&pic).unwrap())
        .unwrap();
}

#[test]
fn claim_question_names_session_state_and_prs() {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let dir = std::env::temp_dir().join(format!("prw-claimask-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let claude = dir.join("claude");
    std::fs::create_dir_all(claude.join("sessions")).unwrap();
    std::env::set_var("CLAUDE_CONFIG_DIR", &claude);
    let since = clock::parse("2026-11-23T01:22:00Z").unwrap();

    let mut conn = store::open(std::path::Path::new(":memory:")).unwrap();

    assert!(ClaimAsk::of(&conn, "ABC-123").is_err());

    put_claim(
        &conn,
        "ABC-123",
        Holder::Own {
            by: "me".into(),
            why: "by hand".into(),
        },
    );
    assert!(ClaimAsk::of(&conn, "ABC-123").is_err());

    put_claim(&conn, "ABC-123", Holder::Session("ORD-734-orders".into()));
    let not_running = ClaimAsk::of(&conn, "ABC-123").unwrap();
    assert_eq!(not_running["title"], "Claim ABC-123 for PR Watch?");
    assert_eq!(
        not_running["sub"],
        "ORD-734-orders has it and is not running.\nPR Watch plans it again."
    );

    let working = Record {
        kind: Kind::Mine,
        key: prw_sessions::SessionKey::parse("ABC-123"),
        state: "working".into(),
        since,
        ..Record::new("ORD-734-orders".parse().unwrap())
    };
    Record::claim(&mut conn, &working, false).unwrap();
    conn.write(|tx| {
        tx.exec(
            "UPDATE sessions SET state = 'working', since = ?1 WHERE id = 'ORD-734-orders'",
            [since],
        )
    })
    .unwrap();
    put_pr(&conn, "orders#206", "ABC-123", false);
    let one_pr = ClaimAsk::of(&conn, "ABC-123").unwrap();
    assert_eq!(
        one_pr["sub"],
        "ORD-734-orders has it, working since 01:22.\nPR Watch looks after #206 again, and may rebase and push it. The session keeps running and is told."
    );

    conn.write(|tx| {
        tx.exec(
            "UPDATE sessions SET state = 'idle' WHERE id = 'ORD-734-orders'",
            [],
        )
    })
    .unwrap();
    put_pr(&conn, "orders#207", "ABC-123", false);
    put_pr(&conn, "orders#205", "ABC-123", true);
    let two_prs = ClaimAsk::of(&conn, "ABC-123").unwrap();
    assert_eq!(
        two_prs["sub"],
        "ORD-734-orders has it, idle since 01:22.\nPR Watch looks after #206 and #207 again, and may rebase and push them. The session keeps running and is told."
    );

    put_claim(&conn, "ABC-124", Holder::Terminal);
    let terminal = ClaimAsk::of(&conn, "ABC-124").unwrap();
    assert_eq!(
        terminal["sub"],
        "Claimed from a terminal. No session is known.\nPR Watch plans it again."
    );

    put_claim(&conn, "ABC-125", Holder::Tool("the board".into()));
    let tool = ClaimAsk::of(&conn, "ABC-125").unwrap();
    assert_eq!(
        tool["sub"],
        "the board has it. No session is known.\nPR Watch plans it again."
    );

    std::env::remove_var("PRW_ZONE_OFFSET_MINUTES");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_claim_that_cannot_be_read_is_asked_about_with_the_prs_it_frees() {
    let conn = store::open(std::path::Path::new(":memory:")).unwrap();
    let read = json!({"rows": [
        {"key": "ABC-1", "mine": true},
        {"key": "ABC-2", "mine": true, "subtask": true, "parent": {"key": "ABC-1"}},
        {"key": "ABC-3", "mine": true, "subtask": true, "parent": {"key": "ABC-1"}},
    ], "family": []});
    claimed::Claims(&conn)
        .keep_read(std::sync::Arc::new(read))
        .unwrap();
    let broken = |key| {
        keep::Keep::on(&conn)
            .note_put(claimed::NOTE, key, "{")
            .unwrap();
    };
    broken("ABC-1");
    put_pr(&conn, "orders#206", "ABC-2", false);
    put_pr(&conn, "orders#207", "ABC-3", false);

    let asked = ClaimAsk::of(&conn, "ABC-1").unwrap();
    assert_eq!(asked["title"], "Claim ABC-1 for PR Watch?");
    assert_eq!(
        asked["sub"],
        "Its claim cannot be read, so nobody knows who has it.\nPR Watch looks after #206 and #207 again, and may rebase and push them."
    );

    broken("ABC-3");
    let asked = ClaimAsk::of(&conn, "ABC-1").unwrap();
    assert_eq!(
        asked["sub"],
        "Its claim cannot be read, so nobody knows who has it.\nPR Watch looks after #206 again, and may rebase and push it."
    );
}

#[test]
fn only_a_sessions_claim_needs_the_sessions_for_its_question() {
    let path = prw_types::fresh_dir("prw-claimask-unread");
    let db = path.join("pr-watch.db");
    let conn = store::open(&db).unwrap();
    put_claim(&conn, "ABC-123", Holder::Session("ORD-734-orders".into()));
    put_claim(&conn, "ABC-124", Holder::Terminal);
    prw_store::testhelp::TestDb::rename_table(&db, "sessions", "sessions_gone").unwrap();

    let session = ClaimAsk::of(&conn, "ABC-123");
    assert!(matches!(session, Err(Error::Sessions(_))), "{session:?}");
    let terminal = ClaimAsk::of(&conn, "ABC-124").unwrap();
    assert_eq!(
        terminal["sub"],
        "Claimed from a terminal. No session is known.\nPR Watch plans it again."
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}
