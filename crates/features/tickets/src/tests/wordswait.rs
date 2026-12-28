use prw_core::session::Kind;
use prw_core::state::table_of;
use prw_store::registry::Registry;
use prw_store::store;
use prw_store::testhelp::TestDb;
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
    .of(conn, None, None)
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
    let (dir, conn) = world("unread");
    let wait = WordsWait {
        state_dir: &dir,
        now: 10,
        limit: 100,
    };
    built_story("ABC-12", "ABC-13").put(&conn, "ABC-12");
    assert_eq!(
        wait.decide(&conn, "ABC-12", true, true).unwrap().0,
        Owes::Resume
    );

    crate::runparts::keep_unread_session(&conn, "ABC-13-unread", "ABC-13");
    assert_eq!(
        wait.decide(&conn, "ABC-12", true, true).unwrap().0,
        Owes::Session
    );
}

const NOW: i64 = 1_000_000;

fn built_story(key: &str, part: &str) -> KeptLines {
    use crate::rules::part::Part;
    use crate::rules::pull::Pull;

    KeptLines {
        facts: StoryFacts {
            key: key.into(),
            parts: vec![Part {
                key: part.into(),
                mine: true,
                over: true,
                ..Part::default()
            }],
            pulls: vec![Pull {
                ticket: part.into(),
                mine: true,
                ..Pull::default()
            }],
            ..StoryFacts::default()
        },
        qa_empty: true,
        ..KeptLines::default()
    }
}

fn check(dir: &StateDir, conn: &Db, stories: &[&str], ended: &[&str]) -> Vec<String> {
    let named = |keys: &[&str]| keys.iter().map(ToString::to_string).collect::<Vec<_>>();
    let mut followed = Followed::default();
    WordsWait {
        state_dir: dir,
        now: NOW,
        limit: 100,
    }
    .follow(conn, &named(stories), &named(ended), true, &mut followed);
    followed.resume
}

fn open_errors(conn: &Db) -> Vec<String> {
    let records = Record::list(conn, false).unwrap();
    records.into_iter().map(|record| record.source).collect()
}

#[test]
fn a_text_still_owed_stays_owed_with_its_error_when_a_note_cannot_be_read_for_a_moment() {
    for (name, hidden) in [("owed-hidden", "ABC-12 owed"), ("lines-hidden", "ABC-12")] {
        let (dir, conn) = world(name);
        built_story("ABC-12", "ABC-13").put(&conn, "ABC-12");
        owing(&conn, true, false);
        check(&dir, &conn, &["ABC-12"], &[]);
        assert_eq!(open_errors(&conn), ["story-words:ABC-12"], "{hidden}");
        let owed = Keep::on(&conn).note_get(KIND, "ABC-12 owed").unwrap();
        assert!(owed.is_some(), "{hidden}");

        TestDb::hide_note(&conn, KIND, hidden).unwrap();
        check(&dir, &conn, &["ABC-12"], &["ABC-12"]);
        TestDb::show_note(&conn, KIND, hidden).unwrap();

        assert_eq!(
            Keep::on(&conn).note_get(KIND, "ABC-12 owed").unwrap(),
            owed,
            "{hidden}"
        );
        assert_eq!(open_errors(&conn), ["story-words:ABC-12"], "{hidden}");
    }
}

#[test]
fn no_session_writes_a_text_again_that_is_there_but_cannot_be_read_for_a_moment() {
    let given = json!([{"heading": "For QA", "nodes": []}]).to_string();
    for (name, hidden, text) in [
        ("qa-hidden", "ABC-12 qa", "written"),
        ("words-hidden", "ABC-12 words", given.as_str()),
    ] {
        let (dir, conn) = world(name);
        for (story, part) in [("ABC-12", "ABC-13"), ("ABC-20", "ABC-21")] {
            built_story(story, part).put(&conn, story);
        }
        Keep::on(&conn).note_put(KIND, hidden, text).unwrap();

        TestDb::hide_note(&conn, KIND, hidden).unwrap();
        let both = ["ABC-12", "ABC-20"];
        assert_eq!(check(&dir, &conn, &both, &both), ["ABC-20"], "{hidden}");
    }
}

#[test]
fn a_try_whose_session_cannot_be_read_counts_as_failed_and_is_not_the_one_resume() {
    let (dir, mut conn) = world("damaged-try");
    owing(&conn, false, false);
    session(&mut conn);
    crate::runparts::damage_session(&conn, "ABC-13-shop-build");
    let parts = crate::runparts::RunParts::new();

    let said = WordsWait::resume(&parts.run(&dir, None), &mut conn, "ABC-12", 60);

    let line = said.expect("a line says why the session was not told");
    assert!(line.contains("sessions could not be read"), "{line}");
    let owed = WordsWait::read(&conn, "ABC-12").unwrap().unwrap();
    assert_eq!((owed.tries, owed.resumed), (1, false));
}
