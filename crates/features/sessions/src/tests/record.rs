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
