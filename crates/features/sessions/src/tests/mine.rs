use super::*;

#[test]
fn your_session_on_a_ticket_is_named_like_every_session() {
    let record = Mine::ticket_record("PRJ-1725", "orders").unwrap();
    assert_eq!(record.id.as_str(), "PRJ-1725-orders-mine");
    assert_eq!(record.key, crate::sessionkey::SessionKey::parse("PRJ-1725"));
}

#[test]
fn your_session_with_no_conversation_kept_starts_anew_not_with_resume() {
    use prw_core::programs::MockPrograms;
    use prw_core::sessions::MockSessions;
    use std::sync::{Arc, Mutex};

    let root = std::env::temp_dir().join(format!("prw-mine-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (bin, folder) = (root.join("bin"), root.join("orders"));
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::create_dir_all(&folder).unwrap();
    let program = bin.join("claude");
    std::fs::write(&program, "#!/bin/sh\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    std::env::set_var("PRW_PLACES", &bin);
    std::env::set_var("CLAUDE_CONFIG_DIR", root.join("claude"));
    let state = StateDir::new(root.join("state"));
    std::fs::create_dir_all(&*state).unwrap();
    let commands = Arc::new(Mutex::new(Vec::<Vec<String>>::new()));
    let seen = Arc::clone(&commands);
    let mut sessions = MockSessions::new();
    sessions.expect_start().returning(move |_, _, _, command| {
        seen.lock().unwrap().push(command.to_vec());
        Ok(())
    });
    let programs = MockPrograms::new();
    let mine = Mine::of(
        &state,
        &sessions,
        &programs,
        None,
        &folder,
        "let's work on PRJ-1",
    );

    let id = mine.open_ticket("PRJ-1", "orders").unwrap();
    let mut conn = store::open(&state.db()).unwrap();
    Record::set_state(&mut conn, &id, Session::Ended).unwrap();
    assert_eq!(mine.open_ticket("PRJ-1", "orders").unwrap(), id);

    let commands = commands.lock().unwrap().clone();
    let _ = std::fs::remove_dir_all(&root);
    assert_eq!(commands.len(), 2);
    assert_eq!(commands[0][1], "--session-id");
    assert_eq!(
        commands[1][1], "--session-id",
        "Claude kept no conversation of it: --resume ends at once"
    );
}

#[test]
fn your_session_with_a_kept_conversation_resumes_it() {
    use prw_core::programs::MockPrograms;
    use prw_core::sessions::MockSessions;
    use std::sync::{Arc, Mutex};

    let root = std::env::temp_dir().join(format!("prw-mine-kept-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (bin, folder) = (root.join("bin"), root.join("orders"));
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::create_dir_all(&folder).unwrap();
    let program = bin.join("claude");
    std::fs::write(&program, "#!/bin/sh\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let claude_dir = root.join("claude");
    std::env::set_var("PRW_PLACES", &bin);
    std::env::set_var("CLAUDE_CONFIG_DIR", &claude_dir);
    let state = StateDir::new(root.join("state"));
    std::fs::create_dir_all(&*state).unwrap();
    let commands = Arc::new(Mutex::new(Vec::<Vec<String>>::new()));
    let seen = Arc::clone(&commands);
    let mut sessions = MockSessions::new();
    sessions.expect_start().returning(move |_, _, _, command| {
        seen.lock().unwrap().push(command.to_vec());
        Ok(())
    });
    let programs = MockPrograms::new();
    let mine = Mine::of(
        &state,
        &sessions,
        &programs,
        None,
        &folder,
        "let's work on PRJ-2",
    );

    let id = mine.open_ticket("PRJ-2", "orders").unwrap();
    let mut conn = store::open(&state.db()).unwrap();
    let rec = Record::get(&conn, &id).unwrap().unwrap();
    let conv = rec.conversation.unwrap();
    let slug: String = folder
        .to_string_lossy()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let logs = claude_dir.join("projects").join(slug);
    std::fs::create_dir_all(&logs).unwrap();
    std::fs::write(logs.join(format!("{}.jsonl", conv.as_str())), "{}\n").unwrap();
    Record::set_state(&mut conn, &id, Session::Ended).unwrap();
    assert_eq!(mine.open_ticket("PRJ-2", "orders").unwrap(), id);

    let commands = commands.lock().unwrap().clone();
    let _ = std::fs::remove_dir_all(&root);
    assert_eq!(commands.len(), 2);
    assert_eq!(commands[0][1], "--session-id");
    assert_eq!(commands[1][1], "--resume");
}
