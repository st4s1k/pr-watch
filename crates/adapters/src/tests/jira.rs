use super::*;

#[test]
fn a_jira_with_no_site_is_its_own_fail_and_points_to_settings() {
    let root = std::env::temp_dir().join(format!("prw-jira-site-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("config.json"), "{}\n").unwrap();
    let said = Jira::credentials(&StateDir::new(root.clone())).err();
    let _ = fs::remove_dir_all(&root);
    let Some(Fail::NoSite(said)) = said else {
        panic!("no site is not a missing login");
    };
    assert!(said.contains("Settings › Jira"), "{said}");
}

#[test]
fn jira_call_span_records_status_ok_and_why() {
    use std::io::{Read, Write};
    use std::net::TcpListener;

    use prw_core::spans::Spans;

    let root = std::env::temp_dir().join(format!("prw-jira-span-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let state = StateDir::new(root.clone());

    let fake = testkit::FakeJira::start(&[
        ("GET /err", "500 {\"errorMessages\":[\"boom\"]}"),
        ("GET /bad-json", "not json"),
        ("GET /ok", "{\"ok\":true}"),
    ]);
    let jira = Jira::with_client(
        &fake.url,
        Login {
            email: "a@b.c".into(),
            token: "SECRET-JIRA-TOKEN".into(),
        },
        Jira::client().unwrap(),
    );

    let ((), lines) = Spans::caught(&state, || {
        let _ = jira.get("/err");
        let _ = jira.get("/bad-json");
        let _ = jira.get("/ok");
    });
    assert_eq!(lines.len(), 3, "{lines:?}");
    assert_eq!(lines[0]["span"], "jira.call");
    assert_eq!(lines[0]["status"], 500);
    assert_eq!(lines[0]["ok"], false);
    assert_eq!(lines[0]["why"], "http");

    assert_eq!(lines[1]["span"], "jira.call");
    assert_eq!(lines[1]["status"], 200);
    assert_eq!(lines[1]["ok"], false);
    assert_eq!(lines[1]["why"], "garbled");

    assert_eq!(lines[2]["span"], "jira.call");
    assert_eq!(lines[2]["status"], 200);
    assert_eq!(lines[2]["ok"], true);
    assert!(lines[2].get("why").is_none(), "{:?}", lines[2]);

    let raw = serde_json::to_string(&lines).unwrap();
    assert!(!raw.contains("SECRET-JIRA-TOKEN"), "{raw}");

    let closed_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let closed_addr = closed_listener.local_addr().unwrap();
    drop(closed_listener);
    let closed_jira = Jira::with_client(
        &format!("http://{closed_addr}"),
        Login {
            email: "a@b.c".into(),
            token: "t".into(),
        },
        Jira::client().unwrap(),
    );
    let state_conn = StateDir::new(root.join("conn"));
    fs::create_dir_all(state_conn.logs()).unwrap();
    let ((), conn_lines) = Spans::caught(&state_conn, || {
        let _ = closed_jira.get("/ok");
    });
    assert_eq!(conn_lines.len(), 1, "{conn_lines:?}");
    assert!(conn_lines[0].get("status").is_none(), "{conn_lines:?}");
    assert_eq!(conn_lines[0]["ok"], false);
    assert_eq!(conn_lines[0]["why"], "connect");

    let slow = TcpListener::bind("127.0.0.1:0").unwrap();
    let slow_addr = slow.local_addr().unwrap();
    let handle = std::thread::spawn(move || {
        if let Ok((mut stream, _)) = slow.accept() {
            let mut buf = [0u8; 256];
            let _ = stream.read(&mut buf);
            std::thread::sleep(Duration::from_millis(200));
            let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{}");
        }
    });
    let slow_jira = Jira::with_client(
        &format!("http://{slow_addr}"),
        Login {
            email: "a@b.c".into(),
            token: "t".into(),
        },
        Jira::client().unwrap(),
    );
    let state_timeout = StateDir::new(root.join("timeout"));
    fs::create_dir_all(state_timeout.logs()).unwrap();
    let ((), timeout_lines) = Spans::caught(&state_timeout, || {
        let req = slow_jira.http.get(format!("{}/slow", slow_jira.site()));
        let _ = slow_jira.answer(
            &JiraCall::of("GET", "/slow"),
            req,
            Duration::from_millis(50),
        );
    });
    let _ = handle.join();
    let _ = fs::remove_dir_all(&root);

    assert_eq!(timeout_lines.len(), 1, "{timeout_lines:?}");
    assert!(
        timeout_lines[0].get("status").is_none(),
        "{timeout_lines:?}"
    );
    assert_eq!(timeout_lines[0]["ok"], false);
    assert_eq!(timeout_lines[0]["why"], "timeout");
}

#[test]
fn jira_call_span_names_its_call_and_search_page() {
    use prw_core::spans::Spans;

    let root = std::env::temp_dir().join(format!("prw-jira-kind-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let state = StateDir::new(root.clone());
    let fake = testkit::FakeJira::start(&[
        ("GET /rest/api/3/issue/PRJ-7", "{}"),
        ("GET /rest/api/3/field", "[]"),
        ("GET /rest/agile/1.0/board/42/configuration", "{}"),
        ("POST /rest/api/3/search/jql", "{\"issues\":[]}"),
    ]);
    let jira = Jira::with_client(
        &fake.url,
        Login {
            email: "a@b.c".into(),
            token: "t".into(),
        },
        Jira::client().unwrap(),
    );

    let ((), lines) = Spans::caught(&state, || {
        let _ = jira.get("/rest/api/3/issue/PRJ-7?fields=status,assignee");
        let _ = jira.search(&serde_json::json!({"jql": "key in (PRJ-7)"}), 2);
        let _ = jira.get("/rest/api/3/field");
        let _ = jira.get("/rest/agile/1.0/board/42/configuration");
    });
    let _ = fs::remove_dir_all(&root);

    assert_eq!(lines.len(), 4, "{lines:?}");
    assert_eq!(lines[0]["kind"], "GET /rest/api/3/issue/{key}");
    assert!(lines[0].get("page").is_none(), "{:?}", lines[0]);
    assert_eq!(lines[1]["kind"], "POST /rest/api/3/search/jql");
    assert_eq!(lines[1]["page"], 2);
    assert_eq!(lines[2]["kind"], "GET /rest/api/3/field");
    assert_eq!(
        lines[3]["kind"],
        "GET /rest/agile/1.0/board/{n}/configuration"
    );
    let raw = serde_json::to_string(&lines).unwrap();
    assert!(!raw.contains("PRJ-7"), "{raw}");
    assert!(!raw.contains("127.0.0.1"), "{raw}");
}

#[test]
fn jira_drop_cut_and_timeout_are_network_failures() {
    let fake = testkit::FakeJira::start(&[
        ("GET /drop", "drop"),
        ("GET /cut", r#"cut 5 {"ok":true,"more":"body"}"#),
        ("GET /slow", r#"sleep 400 {"ok":true}"#),
    ]);
    let jira = Jira::with_client(
        &fake.url,
        Login {
            email: "a@b.c".into(),
            token: "t".into(),
        },
        Jira::client().unwrap(),
    );
    let cases = [
        ("drop", "/drop", Duration::from_secs(5)),
        ("cut", "/cut", Duration::from_secs(5)),
        ("timeout", "/slow", Duration::from_millis(80)),
    ];
    for (name, path, limit) in cases {
        let req = jira.asking(
            jira.http.get(format!("{}{path}", jira.site())),
            "application/json",
        );
        let err = jira
            .answer_json(&JiraCall::of("GET", path), req, limit)
            .expect_err(&format!("{name} must fail"));
        assert!(err.is_network(), "{name}: {err:?}");
        assert!(
            matches!(
                err,
                Fail::Network {
                    reach: Reach::Lost,
                    ..
                }
            ),
            "{name}: {err:?}"
        );
    }
}

#[cfg(unix)]
#[test]
fn saving_over_a_wider_login_file_leaves_it_readable_by_the_owner_only() {
    use std::os::unix::fs::PermissionsExt;
    let root = std::env::temp_dir().join(format!("prw-jira-save-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    for mode in [0o644, 0o640, 0o666] {
        let file = root.join(format!("credentials-{mode:o}"));
        fs::write(&file, "JIRA_EMAIL=old@b.c\nJIRA_TOKEN=old\n").unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(mode)).unwrap();
        write_login(&file, "a@b.c", "new").unwrap();
        assert_eq!(
            fs::metadata(&file).unwrap().permissions().mode() & 0o777,
            0o600,
            "{mode:o}"
        );
        assert_eq!(
            fs::read_to_string(&file).unwrap(),
            "JIRA_EMAIL=a@b.c\nJIRA_TOKEN=new\n"
        );
    }
    let fresh = root.join("credentials-new");
    write_login(&fresh, "a@b.c", "new").unwrap();
    assert_eq!(
        fs::metadata(&fresh).unwrap().permissions().mode() & 0o777,
        0o600
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn forget_removes_the_saved_jira_file_and_ignores_a_missing_one() {
    let _s = testkit::Sandbox::answering(&serde_json::json!([]));
    let file = save("a@b.c", "made-up-jira-token").unwrap();
    assert!(file.exists());

    forget().expect("removed");
    assert!(!file.exists());

    forget().expect("missing file is done");
}
