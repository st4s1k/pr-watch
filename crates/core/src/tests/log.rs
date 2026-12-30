use super::*;

#[test]
fn only_the_app_s_own_events_are_logged() {
    let state =
        StateDir::new(std::env::temp_dir().join(format!("prw-log-own-{}", std::process::id())));
    let _ = std::fs::remove_dir_all(state.join(""));
    std::fs::create_dir_all(state.join("")).unwrap();
    let subscriber = tracing_subscriber::registry().with(Logs::new(&state).layer());
    tracing::subscriber::with_default(subscriber, || {
        tracing::debug!(target: "hyper_util::client::legacy::pool", "take?");
        tracing::info!(target: "prw_review::press", "a");
        action("b");
        event("c");
        tracing::info!(target: "state-machine", "d");
    });
    let read = |name: &str| std::fs::read_to_string(state.log(name)).unwrap_or_default();
    let lines: Vec<String> = read(ACTIONS)
        .lines()
        .map(|line| line.split_once(' ').unwrap().1.to_string())
        .collect();
    assert_eq!(lines, ["a", "b"]);
    assert!(read(EVENTS).trim_end().ends_with(" c"));
    assert!(read(STATE_MACHINE).trim_end().ends_with(" d"));
}

#[test]
fn log_lines_redact_secrets_and_keep_plain_lines_under_limit() {
    let state =
        StateDir::new(std::env::temp_dir().join(format!("prw-log-redact-{}", std::process::id())));
    let _ = std::fs::remove_dir_all(state.join(""));
    std::fs::create_dir_all(state.join("")).unwrap();
    let atlassian = concat!("ATATT", "3xFfGF0aBcDeFgHiJkLmNoPqR==");
    let url_tok = "tok987654321";
    let anthropic = concat!("sk-ant-", "api03-abcdefghijklmnopqrstuvwxyz");
    let google = concat!("AIza", "SyAbCdEfGhIjKlMnOpQrStUvWxYz0123456");
    let long_plain = "a".repeat(1200);

    let subscriber = tracing_subscriber::registry().with(Logs::new(&state).layer());
    tracing::subscriber::with_default(subscriber, || {
        action(&format!("jira {atlassian} failed"));
        Logs::new(&state).line(
            ACTIONS,
            &format!("clone https://{url_tok}@host.example/org/repo.git"),
        );
        event(&format!("orders #1: key {anthropic}"));
        action(&format!("app: panicked at src/main.rs:1: key={google}"));
        action("plain line stays");
        Logs::new(&state).line(ACTIONS, &long_plain);
    });

    let actions = std::fs::read_to_string(state.log(ACTIONS)).unwrap();
    let events = std::fs::read_to_string(state.log(EVENTS)).unwrap();
    for secret in [atlassian, url_tok, google] {
        assert!(
            !actions.contains(secret),
            "actions leaked {secret}: {actions}"
        );
    }
    assert!(
        !events.contains(anthropic),
        "events leaked {anthropic}: {events}"
    );
    assert!(actions.contains("<secret>"), "{actions}");
    assert!(events.contains("<secret>"), "{events}");
    assert!(
        actions
            .lines()
            .any(|line| line.ends_with(" plain line stays")),
        "{actions}"
    );
    let last_payload = actions.lines().last().unwrap().split_once(' ').unwrap().1;
    assert_eq!(last_payload.chars().count(), LONGEST);
}

#[test]
fn a_line_into_a_folder_that_is_there_makes_no_folder() {
    let dir = prw_types::fresh_dir("prw-log-folder-there");
    let path = dir.join("actions.log");
    reset_folder_makes();
    for n in 0..100 {
        append(&path, &format!("line {n}\n"));
    }
    assert_eq!(folder_makes(), 0);
    assert_eq!(std::fs::read_to_string(&path).unwrap().lines().count(), 100);
}

#[test]
fn the_first_line_makes_a_missing_folder_once() {
    let dir = prw_types::fresh_dir("prw-log-folder-missing");
    let path = dir.join("state").join("logs").join("actions.log");
    reset_folder_makes();
    append(&path, "line 0\n");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "line 0\n");
    assert_eq!(folder_makes(), 1);
    for n in 1..100 {
        append(&path, &format!("line {n}\n"));
    }
    assert_eq!(folder_makes(), 1);
    let want: Vec<String> = (0..100).map(|n| format!("line {n}")).collect();
    let text = std::fs::read_to_string(&path).unwrap();
    assert_eq!(text.lines().collect::<Vec<_>>(), want);
}

#[test]
fn a_folder_gone_between_two_lines_is_made_again() {
    let dir = prw_types::fresh_dir("prw-log-folder-gone");
    let folder = dir.join("logs");
    let path = folder.join("actions.log");
    append(&path, "first\n");
    std::fs::remove_dir_all(&folder).unwrap();
    append(&path, "second\n");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "second\n");
}

#[test]
fn silenced_state_dir_does_not_recreate_logs_after_purge() {
    let dir = prw_types::fresh_dir("prw-log-silenced");
    let state = StateDir::new(dir.join("state"));
    let subscriber = tracing_subscriber::registry().with(Logs::new(&state).layer());
    Logs::new(&state).line(ACTIONS, "before");
    assert!(state.log(ACTIONS).is_file());

    Logs::new(&state).silence();
    std::fs::remove_dir_all(&*state).unwrap();
    tracing::subscriber::with_default(subscriber, || {
        action("after uninstall");
    });
    Logs::new(&state).line(DASHBOARD, "Quit: app stopped");

    assert!(!state.exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn jira_exports_and_early_logs_use_private_permissions() {
    use std::os::unix::fs::PermissionsExt;

    let root = prw_types::fresh_dir("prw-early-private-perms");
    let log_state = StateDir::new(root.join("log-state"));
    Logs::new(&log_state).line(ACTIONS, "early boot line");
    assert_eq!(
        std::fs::metadata(&*log_state).unwrap().permissions().mode() & 0o777,
        0o700
    );
    assert_eq!(
        std::fs::metadata(log_state.logs())
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o700
    );
    assert_eq!(
        std::fs::metadata(log_state.log(ACTIONS))
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o600
    );

    let cfg_state = StateDir::new(root.join("cfg-state"));
    crate::config::Settings::put(&cfg_state, &["check_interval"], serde_json::json!(60)).unwrap();
    assert_eq!(
        std::fs::metadata(&*cfg_state).unwrap().permissions().mode() & 0o777,
        0o700
    );
    assert_eq!(
        std::fs::metadata(cfg_state.config())
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o600
    );

    let screen_state = StateDir::new(root.join("screen-state"));
    let id: prw_types::sessionid::SessionId = "build-ord-1".parse().unwrap();
    crate::session::last::LastScreens::new(&screen_state).keep(
        &id,
        &serde_json::json!({"text": "secret scrollback"}),
        "done",
        100,
    );
    assert_eq!(
        std::fs::metadata(&*screen_state)
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o700
    );
    assert_eq!(
        std::fs::metadata(screen_state.join("sessions"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o700
    );
    assert_eq!(
        std::fs::metadata(screen_state.session_screen(&id))
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o600
    );

    let _ = std::fs::remove_dir_all(&root);
}
