use super::*;

#[test]
fn heads_up_and_ask_architect_sort_doc_lag_and_against_once() {
    let standing = vec![
        json!({"id": "d1", "text": "Use pure rules", "link": "https://doc/d1", "at": "2026-12-01T00:00:00Z"}),
        json!({"id": "d2", "text": "One port per host", "link": "https://doc/d2", "at": "2026-12-02T00:00:00Z"}),
    ];
    let verdicts = vec![
        json!({"id": "d1", "verdict": "doc lag"}),
        json!({"id": "d2", "verdict": "against", "says": "Two ports exist", "link": "https://doc/new"}),
    ];
    let lag = ForReviewRule::heads_up(&standing, &verdicts);
    assert_eq!(lag, vec!["architecture not yet updated for Use pure rules"]);

    let outcome = ForReviewRule::ask_architect(
        ArchitectSnap {
            pr: "orders#7",
            standing: &standing,
            asked: HashSet::new(),
            existing: Vec::new(),
            now: 1_762_074_000,
        },
        &verdicts,
    )
    .unwrap();
    assert_eq!(outcome.added_ids, vec!["q1"]);
    assert_eq!(outcome.all_questions[0]["decision"], "d2");
}
