use super::*;
use prw_types::clock;

fn ended(at: &str) -> ReviewNotes {
    ReviewNotes {
        reviewed_at: at.into(),
        ..ReviewNotes::default()
    }
}

fn read(at: &str) -> i64 {
    clock::parse(at).unwrap()
}

#[test]
fn a_pass_that_ended_after_the_read_wins_over_the_picture() {
    let notes = ended("2026-11-19T14:32:15Z");
    assert!(notes.ended_after(read("2026-11-19T14:29:07Z")));
    assert!(notes.ended_after(read("2026-11-19T14:32:15Z")));
    assert!(!notes.ended_after(read("2026-11-19T14:33:00Z")));
    assert!(!ended("").ended_after(read("2026-11-19T14:29:07Z")));
}

#[test]
fn the_summary_note_reaches_the_card() {
    let conn = prw_store::store::open(std::path::Path::new(":memory:")).unwrap();
    prw_store::keep::Keep::on(&conn)
        .note_put(prw_pr::items::SUMMARY, "o/r#1", "S")
        .unwrap();
    let notes = ReviewNotes::of(&conn, "o/r#1", None, "").unwrap();
    assert_eq!(notes.summary, "S");
}

fn running_note(conn: &prw_store::store::Db, state: &str, paused: bool) -> Value {
    conn.write(|tx| {
        tx.exec(
            "INSERT OR REPLACE INTO sessions (id, kind, key, pr, job, host, claude, since, state)
             VALUES ('s1', 'review', '', 'o/r#1', 'j', 'h', '', 1, ?1)",
            prw_store::store::params![state],
        )
    })
    .unwrap();
    let mut background = serde_json::json!({"phase": "reviewing", "session": "s1"});
    if paused {
        background["paused"] = serde_json::json!("2026-11-02T09:50:00Z");
    }
    prw_store::keep::Keep::on(conn)
        .note_put(
            REVIEW,
            "o/r#1",
            &serde_json::json!({"background": background}).to_string(),
        )
        .unwrap();
    ReviewNotes::of(conn, "o/r#1", None, "").unwrap().note
}

#[test]
fn a_review_whose_session_waits_at_a_question_says_it_asks() {
    let conn = prw_store::store::open(std::path::Path::new(":memory:")).unwrap();
    assert_eq!(
        running_note(&conn, "working", false)["background"]["asking"],
        Value::Null
    );
    assert_eq!(
        running_note(&conn, "waits_for_approval", false)["background"]["asking"],
        true
    );
    assert_eq!(
        running_note(&conn, "working", false)["background"]["asking"],
        Value::Null,
        "the next event: no question any more"
    );
    assert_eq!(
        running_note(&conn, "waits_for_approval", true)["background"]["asking"],
        Value::Null,
        "a paused review needs nobody"
    );
}
