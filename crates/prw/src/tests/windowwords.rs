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
