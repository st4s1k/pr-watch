use super::*;

#[test]
fn ended_fixes_reads_only_ended_fix_sessions_for_that_pr() {
    let dir = std::env::temp_dir().join(format!("prw-card-fixes-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let conn = prw_store::store::open(&dir.join("pr-watch.db")).unwrap();
    for (id, kind, pr, state, began, event_at) in [
        (
            "PRJ-191-accounts-191-fix",
            "fix",
            "accounts#191",
            "ended",
            100,
            150,
        ),
        ("live-fix", "fix", "accounts#191", "working", 200, 0),
        ("review-1", "review", "accounts#191", "ended", 300, 350),
        ("other-fix", "fix", "accounts#192", "ended", 400, 450),
    ] {
        conn.write(|tx| tx.exec(
            &format!(
                "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state, began, event_at)
                 VALUES (?1, ?2, ?2, ?3, '', '', '', {began}, ?4, {began}, {event_at})"
            ),
            [id, kind, pr, state],
        ))
        .unwrap();
    }
    let fixes = Card::ended_fixes(&conn, "accounts#191").unwrap();
    assert_eq!(
        fixes,
        vec![EndedFix {
            id: "PRJ-191-accounts-191-fix".into(),
            ended_at: 150,
        }]
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_ticket_with_only_a_note_does_not_wait_for_a_decision() {
    let conn = prw_store::store::open(std::path::Path::new(":memory:")).unwrap();
    let kept = json!([
        {"id": "q1", "for": "architect", "blocks": "", "note": true, "answer": null},
        {"id": "q2", "for": "lead", "blocks": "the build", "answer": null}
    ]);
    keep::Keep::on(&conn)
        .note_put(QUESTIONS, "PRJ-2", &kept.to_string())
        .unwrap();
    assert_eq!(
        Card::blocking_questions(&conn, Some(&"PRJ-2".parse().unwrap())),
        vec!["lead"]
    );
}

#[test]
fn a_decided_blocking_question_does_not_wait_for_a_decision() {
    let conn = prw_store::store::open(std::path::Path::new(":memory:")).unwrap();
    let kept = json!([
        {"id": "q1", "for": "architect", "blocks": "the build", "answer": null, "decided": "Ticket closed in Jira"},
        {"id": "q2", "for": "lead", "blocks": "the build", "answer": null, "decided": null}
    ]);
    keep::Keep::on(&conn)
        .note_put(QUESTIONS, "PRJ-3", &kept.to_string())
        .unwrap();
    assert_eq!(
        Card::blocking_questions(&conn, Some(&"PRJ-3".parse().unwrap())),
        vec!["lead"]
    );
}
