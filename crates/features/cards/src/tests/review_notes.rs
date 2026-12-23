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

fn running_note(conn: &prw_store::store::Db, state: &str, paused: bool) -> ReviewCardNote {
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
    assert!(
        !running_note(&conn, "working", false)
            .background
            .unwrap()
            .activity
            .asking
    );
    assert!(
        running_note(&conn, "waits_for_approval", false)
            .background
            .unwrap()
            .activity
            .asking
    );
    assert!(
        !running_note(&conn, "working", false)
            .background
            .unwrap()
            .activity
            .asking,
        "the next event: no question any more"
    );
    assert!(
        !running_note(&conn, "waits_for_approval", true)
            .background
            .unwrap()
            .activity
            .asking,
        "a paused review needs nobody"
    );
}

#[test]
fn a_review_note_that_does_not_parse_is_logged() {
    let conn = prw_store::store::open(std::path::Path::new(":memory:")).unwrap();
    prw_store::keep::Keep::on(&conn)
        .note_put(REVIEW, "o/r#1", "{not json")
        .unwrap();
    let (notes, lines) =
        prw_core::log::captured(|| ReviewNotes::of(&conn, "o/r#1", None, "").unwrap());
    assert!(!notes.queued());
    assert!(!notes.running());
    assert!(
        lines.iter().any(|line| line.contains("o/r#1")),
        "expected a log line naming the card, got: {lines:?}"
    );
}
