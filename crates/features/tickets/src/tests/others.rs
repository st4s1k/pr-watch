use super::*;
use crate::question::NewQuestion;
use prw_core::store;

fn conn() -> Connection {
    store::open(std::path::Path::new(":memory:")).expect("an in-memory db")
}

#[test]
fn a_decision_with_no_link_is_kept_and_the_storys_next_review_reads_it_as_the_newest() {
    let mut conn = conn();
    let story = Others { key: "PRJ-2121" };
    story
        .decision(
            &mut conn,
            "Flags default to false",
            "https://docs.example.test/d1",
            100,
        )
        .expect("a decision with its link");
    story
        .decision(&mut conn, "Ship it behind the flag", "", 200)
        .expect("a decision made in the chat needs no link");
    let shown = story.shown(&conn);
    assert_eq!(shown[0]["text"], "Ship it behind the flag", "{shown:?}");
    assert_eq!(shown.len(), 2);
}

#[test]
fn a_note_leaves_waits_for_a_decision_and_stays_listed_until_you_settle_it() {
    let mut conn = conn();
    let parts = json!({"title": "Two columns are there already"});
    let id = Question::add(
        &mut conn,
        "PRJ-2121",
        &NewQuestion {
            role: "architect",
            blocks: "the build",
            parts: &parts,
            pr: None,
            decision: None,
            note: true,
        },
        100,
    )
    .unwrap();
    let listed = Others::questions(&conn, &["PRJ-2121"]);
    assert_eq!(
        (&listed[0]["kind"], &listed[0]["blocks"]),
        (&json!("note"), &json!("")),
        "a note blocks nothing"
    );
    assert!(Others::waits(&conn, "PRJ-2121", Some(&id)));
    let mut all = Question::all(&conn, "PRJ-2121");
    all[0]["decided"] = json!("2026-12-01T10:00:00Z");
    Question::keep_all(&mut conn, "PRJ-2121", &all).unwrap();
    assert_eq!(Others::questions(&conn, &["PRJ-2121"]), Vec::<Value>::new());
    assert!(!Others::waits(&conn, "PRJ-2121", Some(&id)));
}
