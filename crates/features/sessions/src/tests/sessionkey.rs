use super::*;
use prw_store::store;
use std::path::Path;

#[test]
fn parses_prints_and_queries_every_variant() {
    let ticket: SessionKey = "PRJ-1".parse().unwrap();
    let part: SessionKey = "PRJ-1@orders".parse().unwrap();
    let pr: SessionKey = "orders#12".parse().unwrap();
    let slug_pr: SessionKey = "acme-orders#12".parse().unwrap();
    let chat: SessionKey = "chat-1".parse().unwrap();
    let empty: SessionKey = "".parse().unwrap();

    let prj1: TicketKey = "PRJ-1".parse().unwrap();
    assert_eq!(ticket, SessionKey::Ticket(prj1.clone()));
    assert_eq!(ticket.to_string(), "PRJ-1");
    assert_eq!(ticket.ticket(), Some(&prj1));
    assert_eq!(ticket.part_repo(), None);
    assert!(!ticket.is_empty());

    assert_eq!(
        part,
        SessionKey::Part(prj1.clone(), "orders".parse().unwrap())
    );
    assert_eq!(part.to_string(), "PRJ-1@orders");
    assert_eq!(part.ticket(), Some(&prj1));
    assert_eq!(part.part_repo(), Some(&"orders".parse().unwrap()));
    assert!(!part.is_empty());

    assert_eq!(pr, SessionKey::Pr("orders#12".parse().unwrap()));
    assert_eq!(pr.to_string(), "orders#12");
    assert_eq!(pr.ticket(), None);

    assert_eq!(slug_pr, SessionKey::Pr("acme-orders#12".parse().unwrap()));
    assert_eq!(slug_pr.to_string(), "acme-orders#12");

    assert_eq!(chat, SessionKey::Chat("chat-1".into()));
    assert_eq!(chat.to_string(), "chat-1");
    assert_eq!(chat.ticket(), None);

    assert_eq!(empty, SessionKey::Empty);
    assert_eq!(empty.to_string(), "");
    assert_eq!(empty.ticket(), None);
    assert!(empty.is_empty());

    let bad_part = SessionKey::parse("PRJ-1@");
    assert_eq!(bad_part, SessionKey::Chat("PRJ-1@".into()));
    assert_eq!(bad_part.to_string(), "PRJ-1@");
    assert!(bad_part.ticket().is_none());
}

#[test]
fn roundtrips_json_and_sqlite_for_every_variant() {
    let conn = store::open(Path::new(":memory:")).unwrap();
    conn.execute("CREATE TABLE t (n INTEGER, k TEXT NOT NULL)", [])
        .unwrap();
    let cases = ["PRJ-1", "PRJ-1@orders", "orders#12", "chat-1", ""];
    for (n, raw) in cases.iter().enumerate() {
        let parsed = SessionKey::parse(raw);
        let json = serde_json::to_string(&parsed).unwrap();
        assert_eq!(json, format!("\"{raw}\""));
        assert_eq!(serde_json::from_str::<SessionKey>(&json).unwrap(), parsed);

        conn.execute(
            "INSERT INTO t (n, k) VALUES (?1, ?2)",
            rusqlite::params![i64::try_from(n).unwrap(), parsed],
        )
        .unwrap();
        let got: SessionKey = conn
            .query_row(
                "SELECT k FROM t WHERE n = ?1",
                [i64::try_from(n).unwrap()],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(got, parsed);
    }
}
