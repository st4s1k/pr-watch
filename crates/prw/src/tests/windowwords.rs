use super::*;

#[test]
fn check_now_answers_why_it_could_not_when_no_serve_runs() {
    let folder = std::env::temp_dir().join(format!("prw-window-words-{}", std::process::id()));
    let said = Served(StateDir::new(folder.clone()))
        .check_now()
        .recv()
        .unwrap();
    assert_eq!(said, "prw serve is not running");
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn window_icon_writes_icns_ico_and_png_files() {
    let folder = std::env::temp_dir().join(format!("prw-window-icon-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();

    let icns = folder.join("AppIcon.icns");
    let ico = folder.join("AppIcon.ico");
    let png = folder.join("icon.png");

    assert_eq!(
        WindowWords::icon(icns.to_str().unwrap(), None),
        Ok(String::new())
    );
    assert_eq!(
        WindowWords::icon(ico.to_str().unwrap(), None),
        Ok(String::new())
    );
    assert_eq!(
        WindowWords::icon(png.to_str().unwrap(), Some(256)),
        Ok(String::new())
    );

    assert!(std::fs::read(&icns).unwrap().starts_with(b"icns"));
    assert!(std::fs::read(&ico).unwrap().starts_with(&[0, 0, 1, 0]));
    assert!(std::fs::read(&png).unwrap().starts_with(b"\x89PNG"));

    let bad = folder.join("icon.txt");
    let err = WindowWords::icon(bad.to_str().unwrap(), None).unwrap_err();
    assert_eq!(err.code, 2);

    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn start_a_fix_session_posts_the_pages_thread_tell_start() {
    let (path, body) = Served::request(CardAction::Start {
        key: "orders#167".into(),
        repo: "orders".into(),
        number: 167,
    });
    assert_eq!(path, "/api/action");
    assert_eq!(
        body,
        json!({"action": "thread-tell", "repo": "orders", "pr": 167, "do": "start"})
    );
}

#[test]
fn a_press_that_prw_serve_accepted_gives_its_words() {
    assert_eq!(
        Served::accepted(200, r#"{"ok": true, "message": "acme/web added"}"#),
        Some("acme/web added".to_string())
    );
}

#[test]
fn a_press_that_prw_serve_refused_is_not_accepted_and_says_why() {
    let refused = r#"{"ok": false, "message": "Name it as owner/name."}"#;
    assert_eq!(Served::accepted(400, refused), None);
    assert_eq!(Served::why(400, refused), "Name it as owner/name.");
    assert_eq!(
        Served::accepted(200, refused),
        None,
        "a 200 that says not ok is a refusal"
    );
}

#[test]
fn an_answer_without_words_says_its_http_status() {
    assert_eq!(
        Served::why(502, "<html>bad gateway</html>"),
        "prw serve answered HTTP 502"
    );
}

#[test]
fn a_refused_set_gives_the_rule_as_its_error() {
    use std::io::{Read, Write};
    let folder = std::env::temp_dir().join(format!("prw-window-set-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let state_dir = StateDir::new(folder.clone());
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    {
        let conn = prw_core::store::open(&state_dir.db()).unwrap();
        prw_core::keep::Keep::on(&conn)
            .serve_put("port", &port.to_string())
            .unwrap();
        prw_core::keep::Keep::on(&conn)
            .serve_put("token", "tok")
            .unwrap();
    }
    let handle = std::thread::spawn(move || {
        // Running::find connects once to check the port, then request connects to send the POST.
        let _ = listener.accept().unwrap();
        let (mut stream, _) = listener.accept().unwrap();
        let mut buf = [0u8; 512];
        let _ = stream.read(&mut buf);
        let body = r#"{"ok":false,"message":"a host name, e.g. github.com"}"#;
        let reply = format!(
            "HTTP/1.1 400 Bad Request\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        );
        stream.write_all(reply.as_bytes()).unwrap();
    });
    let result = Served(state_dir)
        .set_setting("github_host".into(), "bad!".into())
        .recv()
        .unwrap();
    handle.join().unwrap();
    std::fs::remove_dir_all(&folder).unwrap();
    assert_eq!(result, Err("a host name, e.g. github.com".to_string()));
}

#[test]
fn a_refused_jira_test_returns_its_error_message() {
    use std::io::{Read, Write};
    let folder = std::env::temp_dir().join(format!("prw-window-jira-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let state_dir = StateDir::new(folder.clone());
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    {
        let conn = prw_core::store::open(&state_dir.db()).unwrap();
        prw_core::keep::Keep::on(&conn)
            .serve_put("port", &port.to_string())
            .unwrap();
        prw_core::keep::Keep::on(&conn)
            .serve_put("token", "tok")
            .unwrap();
    }
    let handle = std::thread::spawn(move || {
        // Running::find connects once to check the port, then request connects to send the POST.
        let _ = listener.accept().unwrap();
        let (mut stream, _) = listener.accept().unwrap();
        let mut buf = [0u8; 512];
        let _ = stream.read(&mut buf);
        let body = r#"{"ok":false,"message":"HTTP 401: Jira refused this email and token."}"#;
        let reply = format!(
            "HTTP/1.1 400 Bad Request\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        );
        stream.write_all(reply.as_bytes()).unwrap();
    });
    let result = Served(state_dir)
        .test_jira(
            "https://acme.atlassian.net".into(),
            "me@mail.test".into(),
            "tok".into(),
        )
        .recv()
        .unwrap();
    handle.join().unwrap();
    std::fs::remove_dir_all(&folder).unwrap();
    assert_eq!(
        result,
        Err("HTTP 401: Jira refused this email and token.".to_string())
    );
}

#[test]
fn an_answer_of_keys_reads_as_the_changed_keys() {
    let kept = Served::kept_keys(r#"{"keys": {"check-now": "Cmd+K", "next-tab": ""}}"#).unwrap();
    assert_eq!(kept["check-now"], "Cmd+K");
    assert_eq!(kept["next-tab"], "");
    assert_eq!(kept.len(), 2);
    assert!(Served::kept_keys(r#"{"keys": {}}"#).unwrap().is_empty());
    assert!(Served::kept_keys(r#"{"nothing": 1}"#).is_none());
    assert!(Served::kept_keys("<html>").is_none());
}
