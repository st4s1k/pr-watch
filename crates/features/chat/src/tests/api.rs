use super::*;
use prw_core::claudelink::MockClaudeLink;
use prw_core::notifier::MockNotifier;
use prw_core::programs::MockPrograms;
use prw_core::sessions::MockSessions;
use prw_core::store;

#[test]
fn clear_ends_the_session_and_opens_a_clean_chat_and_the_old_thread_stays_kept() {
    let dir = std::env::temp_dir().join(format!("prw-chat-clear-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let state_dir = StateDir::new(&dir);
    let (sessions, programs) = (MockSessions::new(), MockPrograms::new());
    let mut conn = store::open(&dir.join("pr-watch.db")).unwrap();
    let old = Chat::open_record(&mut conn, &json!({"key": "PRJ-7"}), 100).unwrap();
    Chat::add(
        &mut conn,
        &old.id,
        "you",
        "say",
        "Why is it stuck?",
        &json!({}),
        100,
    )
    .unwrap();

    let (status, answer) = Api::new(
        &state_dir,
        &sessions,
        &programs,
        &MockClaudeLink::new(),
        &MockNotifier::new(),
        &mut conn,
        200,
    )
    .clear(&json!({"id": old.id}));

    assert_eq!(status, 200, "{answer}");
    let clean = answer["chat"]["id"].as_str().unwrap();
    assert_ne!(clean, old.id);
    assert_eq!(Chat::get(&conn, clean).unwrap().args, json!({}));
    assert_eq!(Chat::messages(&conn, clean, 0), [] as [Value; 0]);
    assert_eq!(Chat::get(&conn, &old.id).unwrap().state, "ended");
    assert_eq!(
        Chat::messages(&conn, &old.id, 0)[0]["text"],
        "Why is it stuck?"
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_refused_undo_keeps_its_button_and_a_gone_one_loses_it() {
    let dir = std::env::temp_dir().join(format!("prw-chat-undo-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let state_dir = StateDir::new(&dir);
    let (sessions, programs) = (MockSessions::new(), MockPrograms::new());
    let mut conn = store::open(&dir.join("pr-watch.db")).unwrap();
    let chat = Chat::open_record(&mut conn, &json!({}), 100).unwrap();
    for token in ["press refused", "press gone"] {
        Chat::add(
            &mut conn,
            &chat.id,
            "app",
            "changed",
            token,
            &json!({"undo": token}),
            100,
        )
        .unwrap();
    }
    let ns: Vec<i64> = Chat::messages(&conn, &chat.id, 0)
        .iter()
        .map(|one| one["n"].as_i64().unwrap())
        .collect();

    let (refused, _) = Api::new(
        &state_dir,
        &sessions,
        &programs,
        &MockClaudeLink::new(),
        &MockNotifier::new(),
        &mut conn,
        200,
    )
    .undo(&json!({"id": chat.id, "n": ns[0]}), |_, _, _| {
        Err(Undo::Refused("not now".to_string()))
    });
    let (gone, _) = Api::new(
        &state_dir,
        &sessions,
        &programs,
        &MockClaudeLink::new(),
        &MockNotifier::new(),
        &mut conn,
        200,
    )
    .undo(&json!({"id": chat.id, "n": ns[1]}), |_, _, _| {
        Err(Undo::Gone)
    });

    assert_eq!((refused, gone), (409, 409));
    let messages = Chat::messages(&conn, &chat.id, 0);
    assert_eq!(messages[0]["fields"]["undone"], false);
    assert_eq!(messages[1]["fields"]["undone"], true);
    drop(conn);
    let _ = std::fs::remove_dir_all(dir);
}
