use super::*;

#[test]
fn not_changed_written_reply_counts_as_next_check_when_no_push_is_due() {
    let snap = WaitingSnap {
        post_every_reply: true,
        staged_fixes: false,
        open_threads: vec!["t-1".into()],
        said: HashMap::from([("t-1".into(), "not changed: outside".into())]),
        replies: vec![WaitingReply {
            thread: "t-1".into(),
            state: Say::Written,
            since: 1000,
        }],
        has_staged: true,
        push_note: Some((Say::Due, 1000)),
    };
    let tally = WaitingRule::tally(&snap);
    assert_eq!(tally.next_check, 1);
    assert_eq!(tally.written, 0);
    let lines = WaitingRule::lines(&snap);
    assert!(lines.contains(&"reply in t-1: written, posts at the next check".to_string()));
    assert!(lines.contains(&"push: staged, pushes when the lease is clear".to_string()));
    assert!(lines.contains(&"push note: due, posts at the next check".to_string()));
}
