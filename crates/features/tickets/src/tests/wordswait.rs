use prw_core::session::Kind;
use prw_core::state::table_of;
use prw_store::registry::Registry;
use prw_store::store;
use serde_json::{json, Value};

use super::*;
use crate::plan::Plan;
use crate::prs::TicketPrs;
use crate::say::OwnerLine;
use crate::step::Step;

fn world(name: &str) -> (StateDir, Db) {
    let path = std::env::temp_dir().join(format!("prw-wordswait-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).unwrap();
    let dir = StateDir::new(path);
    let conn = store::open(&dir.db()).unwrap();
    (dir, conn)
}

fn owing(conn: &Db, resumed: bool, late: bool) {
    WordsWait::keep(
        conn,
        "ABC-12",
        &KeptOwed {
            what: WHAT.into(),
            ticket: "ABC-13".into(),
            since: 1,
            resumed,
            late,
        },
    );
}

fn card(dir: &StateDir, conn: &Db, key: &str) -> Value {
    OwnerLine {
        state_dir: dir,
        key,
        plan: &Plan::of(dir, key),
        prs: &TicketPrs::default(),
    }
    .of(conn, None)
}

fn session(conn: &mut Db) {
    let id: prw_types::SessionId = "ABC-13-shop-build".parse().unwrap();
    let record = prw_sessions::record::Record {
        kind: Kind::Build,
        key: prw_sessions::SessionKey::parse("ABC-13"),
        host: Some(id.clone()),
        ..prw_sessions::record::Record::new(id)
    };
    prw_sessions::record::Record::claim(conn, &record, false).unwrap();
}

#[test]
fn a_story_owing_for_qa_names_who_moves_next() {
    let (dir, mut conn) = world("card");
    let mut reg = Registry::default();
    reg.add(table_of::<Step>());
    assert_eq!(WordsWait::on_card(&conn, "ABC-12"), None);
    owing(&conn, false, false);
    for key in ["ABC-12", "ABC-13"] {
        let said = card(&dir, &conn, key);
        assert_eq!(
            (&said["owner"], &said["say"]),
            (
                &json!("Nothing for you now:"),
                &json!("For QA is not written: its session writes it.")
            ),
            "{key}"
        );
    }
    owing(&conn, true, false);
    let said = card(&dir, &conn, "ABC-13");
    assert_eq!(said["owner"], "You:", "{said}");
    assert_eq!(
        said["say"],
        "For QA is not written: write it in the ticket's chat."
    );
    session(&mut conn);
    assert_eq!(
        card(&dir, &conn, "ABC-13")["owner"],
        "Nothing for you now:",
        "the resumed session runs"
    );
    owing(&conn, true, true);
    assert_eq!(
        card(&dir, &conn, "ABC-13")["owner"],
        "You:",
        "its time is up"
    );
    assert_eq!(WordsWait::on_card(&conn, "ABC-14"), None);
}
