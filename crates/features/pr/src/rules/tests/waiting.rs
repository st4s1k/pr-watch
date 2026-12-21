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

#[test]
fn the_tally_counts_each_reply_once_by_where_it_stands() {
    let reply = |thread: &str, state: Say| WaitingReply {
        thread: thread.into(),
        state,
        since: 1000,
    };
    let snap = WaitingSnap {
        post_every_reply: false,
        staged_fixes: true,
        open_threads: Vec::new(),
        said: HashMap::new(),
        replies: vec![
            reply("t-1", Say::Written),
            reply("t-2", Say::Written),
            reply("t-3", Say::Due),
            reply("t-4", Say::Sending),
            reply("t-5", Say::Unsure),
            reply("t-6", Say::Posted),
            reply("t-7", Say::Posted),
            reply("t-8", Say::Dropped),
        ],
        has_staged: false,
        push_note: None,
    };
    let tally = WaitingRule::tally(&snap);
    assert_eq!(tally.next_check, 0);
    assert_eq!(tally.written, 2);
    assert_eq!(tally.due, 3);
    assert_eq!(tally.posted, 2);
    assert!(tally.posted_at.is_some());

    let mut next = snap;
    next.post_every_reply = true;
    next.staged_fixes = false;
    next.open_threads = vec!["t-1".into(), "t-2".into()];
    next.said = HashMap::from([
        ("t-1".into(), "not changed: outside".into()),
        ("t-2".into(), "not changed: kept".into()),
    ]);
    next.replies.truncate(2);
    assert_eq!(WaitingRule::tally(&next).next_check, 2);
}

#[test]
fn a_not_changed_reply_posts_at_the_next_check_only_while_no_push_is_due() {
    let said = |pairs: &[(&str, &str)]| -> HashMap<String, String> {
        pairs
            .iter()
            .map(|(id, word)| (id.to_string(), word.to_string()))
            .collect()
    };
    let open = vec!["t-1".to_string(), "t-2".to_string()];
    let quiet = said(&[
        ("t-1", "not changed: kept"),
        ("t-2", "not changed: outside"),
    ]);
    let fixed = said(&[("t-1", "not changed: kept"), ("t-2", "fixed: renamed")]);

    assert!(!WaitingRule::push_due(false, &open, &quiet));
    assert!(WaitingRule::push_due(true, &open, &quiet));
    assert!(WaitingRule::push_due(false, &open, &fixed));

    assert!(WaitingRule::not_changed_open(&open, &quiet, "t-1"));
    assert!(!WaitingRule::not_changed_open(&open, &quiet, "t-9"));
    assert!(!WaitingRule::not_changed_open(&open, &fixed, "t-2"));

    let snap = WaitingSnap {
        post_every_reply: true,
        staged_fixes: false,
        open_threads: open,
        said: fixed,
        replies: vec![WaitingReply {
            thread: "t-1".into(),
            state: Say::Written,
            since: 1000,
        }],
        has_staged: false,
        push_note: None,
    };
    assert!(!WaitingRule::posts_at_next_check(&snap, "t-1"));
    assert_eq!(
        WaitingRule::lines(&snap),
        vec!["reply in t-1: written, posts with the next push".to_string()]
    );
}

#[test]
fn a_posted_reply_tells_the_clock_time_it_went() {
    let snap = WaitingSnap {
        post_every_reply: false,
        staged_fixes: false,
        open_threads: Vec::new(),
        said: HashMap::new(),
        replies: vec![WaitingReply {
            thread: "t-1".into(),
            state: Say::Posted,
            since: 1_766_300_000,
        }],
        has_staged: false,
        push_note: None,
    };
    let at = WaitingRule::tally(&snap).posted_at.unwrap();
    let (hours, minutes) = at.split_once(':').unwrap();
    assert_eq!((hours.len(), minutes.len()), (2, 2), "{at}");
    assert!(hours.parse::<u8>().unwrap() < 24, "{at}");
    assert!(minutes.parse::<u8>().unwrap() < 60, "{at}");
}

#[test]
fn a_posted_reply_and_push_note_say_the_clock_time_they_went() {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let went = clock::parse("2026-11-02T06:03:00Z").unwrap();
    let snap = WaitingSnap {
        post_every_reply: false,
        staged_fixes: false,
        open_threads: Vec::new(),
        said: HashMap::new(),
        replies: vec![WaitingReply {
            thread: "t-1".into(),
            state: Say::Posted,
            since: went,
        }],
        has_staged: false,
        push_note: Some((Say::Posted, went + 60)),
    };
    assert_eq!(
        WaitingRule::tally(&snap).posted_at.as_deref(),
        Some("06:03")
    );
    assert_eq!(
        WaitingRule::lines(&snap),
        vec![
            "reply in t-1: posted 06:03".to_string(),
            "push note: posted 06:04".to_string()
        ]
    );
    std::env::remove_var("PRW_ZONE_OFFSET_MINUTES");
}
