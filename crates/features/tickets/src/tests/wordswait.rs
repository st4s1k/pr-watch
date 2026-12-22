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
use prw_types::fresh_dir;

fn world(name: &str) -> (StateDir, Db) {
    let path = fresh_dir(&format!("prw-wordswait-{name}"));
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
            ..KeptOwed::default()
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

#[test]
fn a_story_that_ends_with_a_no_code_part_resumes_the_session_that_built_a_pr() {
    use crate::rules::part::Part;
    use crate::rules::pull::Pull;

    let (_dir, conn) = world("no-code-last");
    let part = |key: &str| Part {
        key: key.into(),
        mine: true,
        over: true,
        ..Part::default()
    };
    let mut facts = StoryFacts {
        key: "ABC-12".into(),
        parts: vec![part("ABC-13"), part("ABC-14")],
        ..StoryFacts::default()
    };
    assert_eq!(WordsWait::ticket(&conn, "ABC-12", &facts), "ABC-14");
    facts.pulls = vec![Pull {
        ticket: "ABC-13".into(),
        mine: true,
        ..Pull::default()
    }];
    assert_eq!(WordsWait::ticket(&conn, "ABC-12", &facts), "ABC-13");
}

#[test]
fn a_story_owing_for_qa_resumes_nothing_beside_a_session_that_cannot_be_read() {
    use crate::rules::part::Part;
    use crate::rules::pull::Pull;

    let (dir, conn) = world("unread");
    let kept = KeptLines {
        facts: StoryFacts {
            key: "ABC-12".into(),
            parts: vec![Part {
                key: "ABC-13".into(),
                mine: true,
                over: true,
                ..Part::default()
            }],
            pulls: vec![Pull {
                ticket: "ABC-13".into(),
                mine: true,
                ..Pull::default()
            }],
            ..StoryFacts::default()
        },
        qa_empty: true,
        ..KeptLines::default()
    };
    let wait = WordsWait {
        state_dir: &dir,
        now: 10,
        limit: 100,
    };
    kept.put(&conn, "ABC-12");
    assert_eq!(wait.decide(&conn, "ABC-12", true, true).0, Owes::Resume);

    crate::runparts::keep_unread_session(&conn, "ABC-13-unread", "ABC-13");
    assert_eq!(wait.decide(&conn, "ABC-12", true, true).0, Owes::Session);
}
