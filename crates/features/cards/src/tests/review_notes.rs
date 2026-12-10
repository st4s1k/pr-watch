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
