use std::fs;

use super::*;
use prw_types::fresh_dir;

#[test]
fn a_jira_with_no_site_is_its_own_fail_and_points_to_settings() {
    let root = fresh_dir("prw-jira-site");
    fs::write(root.join("config.json"), "{}\n").unwrap();
    let said = Jira::credentials(&StateDir::new(root.clone())).err();
    let _ = fs::remove_dir_all(&root);
    let Some(Fail::NoSite(said)) = said else {
        panic!("no site is not a missing login");
    };
    assert!(said.contains("Settings › Accounts"), "{said}");
}

#[test]
fn jira_403_is_failed_with_status_403_and_401_is_refused() {
    let fake = testkit::FakeJira::start(&[
        ("GET /denied", "403 {\"errorMessages\":[\"No permission\"]}"),
        ("GET /unauth", "401 {\"errorMessages\":[\"Bad token\"]}"),
    ]);
    let jira = Jira::with_pool(
        &fake.url,
        Login {
            email: "a@b.c".into(),
            token: "t".into(),
        },
        Jira::pool_for(&fake.url),
    )
    .unwrap();
    let err403 = jira.get("/denied").unwrap_err();
    match &err403 {
        Fail::Failed {
            status: Some(403),
            line,
        } => assert!(line.contains("No permission"), "{line}"),
        other => panic!("expected Failed 403, got {other:?}"),
    }
    let err401 = jira.get("/unauth").unwrap_err();
    assert!(matches!(err401, Fail::Refused(_)), "{err401:?}");
    assert_eq!(err401.status(), Some(401));
}

#[test]
fn jira_call_span_records_status_ok_and_why() {
    use std::io::{Read, Write};
    use std::net::TcpListener;

    use prw_core::spans::Spans;

    let root = fresh_dir("prw-jira-span");
    let state = StateDir::new(root.clone());

    let fake = testkit::FakeJira::start(&[
        ("GET /err", "500 {\"errorMessages\":[\"boom\"]}"),
        ("GET /bad-json", "not json"),
        ("GET /ok", "{\"ok\":true}"),
    ]);
    let jira = Jira::with_pool(
        &fake.url,
        Login {
            email: "a@b.c".into(),
            token: "SECRET-JIRA-TOKEN".into(),
        },
        Jira::pool_for(&fake.url),
    )
    .unwrap();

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
    let closed_url = format!("http://{closed_addr}");
    let closed_jira = Jira::with_pool(
        &closed_url,
        Login {
            email: "a@b.c".into(),
            token: "t".into(),
        },
        Jira::pool_for(&closed_url),
    )
    .unwrap();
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
    let slow_url = format!("http://{slow_addr}");
    let slow_jira = Jira::with_pool(
        &slow_url,
        Login {
            email: "a@b.c".into(),
            token: "t".into(),
        },
        Jira::pool_for(&slow_url),
    )
    .unwrap();
    let state_timeout = StateDir::new(root.join("timeout"));
    fs::create_dir_all(state_timeout.logs()).unwrap();
    let ((), timeout_lines) = Spans::caught(&state_timeout, || {
        let req = slow_jira
            .http
            .client()
            .unwrap()
            .get(format!("{}/slow", slow_jira.site()));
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

    let root = fresh_dir("prw-jira-kind");
    let state = StateDir::new(root.clone());
    let fake = testkit::FakeJira::start(&[
        ("GET /rest/api/3/issue/PRJ-7", "{}"),
        ("GET /rest/api/3/field", "[]"),
        ("GET /rest/agile/1.0/board/42/configuration", "{}"),
        ("POST /rest/api/3/search/jql", "{\"issues\":[]}"),
    ]);
    let jira = Jira::with_pool(
        &fake.url,
        Login {
            email: "a@b.c".into(),
            token: "t".into(),
        },
        Jira::pool_for(&fake.url),
    )
    .unwrap();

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
    let jira = Jira::with_pool(
        &fake.url,
        Login {
            email: "a@b.c".into(),
            token: "t".into(),
        },
        Jira::pool_for(&fake.url),
    )
    .unwrap();
    let cases = [
        ("drop", "/drop", Duration::from_secs(5)),
        ("cut", "/cut", Duration::from_secs(5)),
        ("timeout", "/slow", Duration::from_millis(80)),
    ];
    for (name, path, limit) in cases {
        let req = jira.asking(
            jira.http
                .client()
                .unwrap()
                .get(format!("{}{path}", jira.site())),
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

#[test]
fn save_and_read_jira_login_keep_token_out_of_argv_and_preserve_when_empty() {
    use prw_core::ticketboard::TicketBoard;
    use prw_core::tokens::TokenPlace;

    let s = testkit::Sandbox::answering(&serde_json::json!([]));
    let state_dir = StateDir::new(s.state());
    let board = RestBoard::new(&state_dir);

    let place = board.save_login("a@b.c", "made-up-jira-token").unwrap();
    assert_eq!(place, TokenPlace::Store);
    for call in s.security_calls() {
        assert!(!call.join(" ").contains("made-up-jira-token"), "{call:?}");
    }

    let cred = board.credential().unwrap();
    assert_eq!(cred.email, "a@b.c");
    assert_eq!(cred.token, "made-up-jira-token");

    let place_keep = board.save_login("b@b.c", "").unwrap();
    assert_eq!(place_keep, TokenPlace::Store);
    let kept = board.credential().unwrap();
    assert_eq!(kept.email, "b@b.c");
    assert_eq!(kept.token, "made-up-jira-token");

    let info = board.login_info();
    assert_eq!(info.email, "b@b.c");
    assert!(info.has_token);
    assert_eq!(info.place, TokenPlace::Store);
}

#[cfg(unix)]
#[test]
fn jira_login_falls_back_to_private_0600_file_when_store_fails() {
    use prw_core::ticketboard::TicketBoard;
    use prw_core::tokens::TokenPlace;
    use std::os::unix::fs::PermissionsExt;

    let s = testkit::Sandbox::answering(&serde_json::json!([]));
    let state_dir = StateDir::new(s.state());
    let board = RestBoard::new(&state_dir);

    std::env::set_var("FAKE_SECURITY_FAIL", "store locked");
    let place = board.save_login("a@b.c", "tok-private-jira").unwrap();
    std::env::remove_var("FAKE_SECURITY_FAIL");

    assert_eq!(place, TokenPlace::File);
    let file = state_dir.tokens().join("jira");
    assert_eq!(
        fs::metadata(&file).unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert_eq!(board.login_info().place, TokenPlace::File);
    assert_eq!(board.credential().unwrap().token, "tok-private-jira");
}

#[test]
fn a_keychain_that_fails_is_not_a_missing_jira_login() {
    use prw_core::ticketboard::signedout::SignedOut;
    use prw_core::ticketboard::TicketBoard;

    let s = testkit::Sandbox::answering(&serde_json::json!([]));
    let state_dir = StateDir::new(s.state());
    fs::write(
        state_dir.config(),
        "{\"jira_site\": \"https://acme.example.com\"}\n",
    )
    .unwrap();
    let board = RestBoard::new(&state_dir);
    assert_eq!(board.sign_in(), Err(SignedOut::NothingSaved));

    std::env::set_var("FAKE_SECURITY_FAIL", "the keychain is locked");

    let failed_read = |result: Result<(), Fail>| match result {
        Err(Fail::Failed { status: None, line }) => assert_eq!(
            line,
            "the keychain did not give the Jira login: the keychain is locked"
        ),
        other => panic!("a failed read is Failed, got {other:?}"),
    };
    failed_read(board.check_login());
    failed_read(board.credential().map(drop));
    failed_read(board.save_login("a@b.c", "").map(drop));
    failed_read(
        board
            .test_login("https://acme.example.com", "a@b.c", "")
            .map(drop),
    );
    assert!(matches!(board.sign_in(), Err(SignedOut::Unread(_))));
}

fn serve_keep_alive(mut stream: std::net::TcpStream, body: &[u8]) {
    use std::io::{Read, Write};

    let mut buf = [0u8; 2048];
    let reply = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: keep-alive\r\n\r\n",
        body.len()
    );
    loop {
        let mut received = Vec::new();
        loop {
            match stream.read(&mut buf) {
                Ok(0) | Err(_) => return,
                Ok(n) => {
                    received.extend_from_slice(&buf[..n]);
                    if received.windows(4).any(|w| w == b"\r\n\r\n") {
                        break;
                    }
                }
            }
        }
        if stream.write_all(reply.as_bytes()).is_err() || stream.write_all(body).is_err() {
            return;
        }
    }
}

#[test]
fn jira_opens_fresh_connection_after_sleep() {
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Mutex;

    use crate::httppool::Stamp;
    use prw_core::ticketboard::TicketBoard;

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let accepts = Arc::new(AtomicUsize::new(0));
    let accepts_in = Arc::clone(&accepts);
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            accepts_in.fetch_add(1, Ordering::SeqCst);
            std::thread::spawn(move || {
                serve_keep_alive(stream, br#"{"accountId":"1","displayName":"A"}"#);
            });
        }
    });

    let stamp = Arc::new(Mutex::new(Stamp {
        wall: 1_000,
        awake: Duration::from_secs(100),
    }));
    let stamp_in = Arc::clone(&stamp);
    let url = format!("http://{addr}");
    let board = RestBoard::with(&url, "a@b.c", "t").with_clock(move || *stamp_in.lock().unwrap());

    board.test_login(&url, "a@b.c", "t").unwrap();
    assert_eq!(accepts.load(Ordering::SeqCst), 1);

    *stamp.lock().unwrap() = Stamp {
        wall: 1_010,
        awake: Duration::from_secs(110),
    };
    board.test_login(&url, "a@b.c", "t").unwrap();
    assert_eq!(accepts.load(Ordering::SeqCst), 1);

    *stamp.lock().unwrap() = Stamp {
        wall: 1_910,
        awake: Duration::from_secs(110),
    };
    board.test_login(&url, "a@b.c", "t").unwrap();
    assert_eq!(accepts.load(Ordering::SeqCst), 2);
}

#[test]
fn jira_get_retries_once_on_dropped_socket_and_post_does_not() {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicUsize, Ordering};

    let start_drop_then_ok = || {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let accepts = Arc::new(AtomicUsize::new(0));
        let accepts_in = Arc::clone(&accepts);
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let n = accepts_in.fetch_add(1, Ordering::SeqCst) + 1;
                let mut stream = stream;
                let mut buf = [0u8; 512];
                let _ = stream.read(&mut buf);
                if n == 1 {
                    drop(stream);
                    continue;
                }
                let _ = stream.write_all(
                    b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 11\r\nConnection: close\r\n\r\n{\"ok\":true}",
                );
            }
        });
        (format!("http://{addr}"), accepts)
    };

    let (get_url, get_accepts) = start_drop_then_ok();
    let get_jira = Jira::with_pool(
        &get_url,
        Login {
            email: "a@b.c".into(),
            token: "t".into(),
        },
        Jira::pool_for(&get_url),
    )
    .unwrap();
    let body = get_jira.get("/ok").unwrap();
    assert_eq!(body["ok"], true);
    assert_eq!(get_accepts.load(Ordering::SeqCst), 2);

    let (post_url, post_accepts) = start_drop_then_ok();
    let post_jira = Jira::with_pool(
        &post_url,
        Login {
            email: "a@b.c".into(),
            token: "t".into(),
        },
        Jira::pool_for(&post_url),
    )
    .unwrap();
    let err = post_jira
        .post("/write", &serde_json::json!({"a": 1}))
        .unwrap_err();
    assert!(err.is_network(), "{err:?}");
    assert_eq!(post_accepts.load(Ordering::SeqCst), 1);
}

#[test]
fn jira_credentials_refuses_non_loopback_http_site() {
    let root = fresh_dir("prw-jira-http-site");
    fs::write(
        root.join("config.json"),
        "{\"jira_site\": \"http://jira.example.com\"}\n",
    )
    .unwrap();
    let err = Jira::credentials(&StateDir::new(root.clone())).err();
    let _ = fs::remove_dir_all(&root);
    assert!(
        matches!(err, Some(Fail::Failed { status: None, ref line }) if line.contains("https://")),
        "{err:?}"
    );
}

#[test]
fn jira_does_not_follow_redirects() {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicUsize, Ordering};

    let target = TcpListener::bind("127.0.0.1:0").unwrap();
    let target_addr = target.local_addr().unwrap();
    let target_hits = Arc::new(AtomicUsize::new(0));
    let hits_in = Arc::clone(&target_hits);
    std::thread::spawn(move || {
        for mut stream in target.incoming().flatten() {
            hits_in.fetch_add(1, Ordering::SeqCst);
            let _ = stream.read(&mut [0; 2048]);
            let _ = stream.write_all(
                b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}",
            );
        }
    });

    let redirect = TcpListener::bind("127.0.0.1:0").unwrap();
    let redirect_url = format!("http://{}", redirect.local_addr().unwrap());
    let location = format!("http://{target_addr}/ok");
    std::thread::spawn(move || {
        for mut stream in redirect.incoming().flatten() {
            let _ = stream.read(&mut [0; 2048]);
            let reply = format!(
                "HTTP/1.1 302 Found\r\nLocation: {location}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            );
            let _ = stream.write_all(reply.as_bytes());
        }
    });

    let jira = Jira::with_pool(
        &redirect_url,
        Login {
            email: "a@b.c".into(),
            token: "secret-jira".into(),
        },
        Jira::pool_for(&redirect_url),
    )
    .unwrap();
    let err = jira.get("/start").unwrap_err();
    assert!(
        matches!(
            err,
            Fail::Failed {
                status: Some(302),
                ..
            }
        ),
        "{err:?}"
    );
    assert_eq!(target_hits.load(Ordering::SeqCst), 0);
}

#[test]
fn jira_rejects_oversize_response_body() {
    use std::io::{Read, Write};
    use std::net::TcpListener;

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let handle = std::thread::spawn(move || {
        if let Ok((mut stream, _)) = listener.accept() {
            let _ = stream.read(&mut [0; 2048]);
            let pad = " ".repeat(17 * 1024 * 1024);
            let total = pad.len() + 2;
            let head = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {total}\r\nConnection: close\r\n\r\n"
            );
            let _ = stream.write_all(head.as_bytes());
            let _ = stream.write_all(pad.as_bytes());
            let _ = stream.write_all(b"{}");
        }
    });

    let jira = Jira::with_pool(
        &url,
        Login {
            email: "a@b.c".into(),
            token: "t".into(),
        },
        Jira::pool_for(&url),
    )
    .unwrap();
    let err = jira.get("/big").unwrap_err();
    let _ = handle.join();
    assert!(
        matches!(err, Fail::Failed { status: Some(200), ref line } if line.contains("exceeded")),
        "{err:?}"
    );
}

#[test]
fn jira_https_client_refuses_non_loopback_http() {
    let client = Jira::client(true).unwrap();
    let err = client
        .get("http://192.0.2.1:81/ok")
        .timeout(Duration::from_secs(2))
        .send()
        .unwrap_err();
    assert!(err.is_builder(), "{err:?}");
}

#[test]
fn jira_bytes_follows_303_and_relative_location() {
    use std::io::{Read, Write};
    use std::net::TcpListener;

    let target = TcpListener::bind("127.0.0.1:0").unwrap();
    let target_addr = target.local_addr().unwrap();
    std::thread::spawn(move || {
        for mut stream in target.incoming().flatten() {
            let _ = stream.read(&mut [0; 2048]);
            let _ = stream.write_all(
                b"HTTP/1.1 200 OK\r\nContent-Length: 9\r\nConnection: close\r\n\r\npng-bytes",
            );
        }
    });

    let origin = TcpListener::bind("127.0.0.1:0").unwrap();
    let origin_url = format!("http://{}", origin.local_addr().unwrap());
    let final_url = format!("http://{target_addr}/file.png");
    std::thread::spawn(move || {
        for mut stream in origin.incoming().flatten() {
            let mut buf = [0; 2048];
            let n = stream.read(&mut buf).unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]);
            let reply = if req.starts_with("GET /start ") {
                "HTTP/1.1 303 See Other\r\nLocation: /step2\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                    .to_string()
            } else {
                format!(
                    "HTTP/1.1 303 See Other\r\nLocation: {final_url}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                )
            };
            let _ = stream.write_all(reply.as_bytes());
        }
    });

    let jira = Jira::with_pool(
        &origin_url,
        Login {
            email: "a@b.c".into(),
            token: "secret-jira".into(),
        },
        Jira::pool_for(&origin_url),
    )
    .unwrap();
    assert_eq!(jira.bytes("/start").unwrap(), b"png-bytes");
}

#[test]
fn jira_bytes_strips_authorization_on_cross_origin_redirect() {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::Mutex;

    let origin_req = Arc::new(Mutex::new(String::new()));
    let cdn_req = Arc::new(Mutex::new(String::new()));

    let cdn = TcpListener::bind("127.0.0.1:0").unwrap();
    let cdn_addr = cdn.local_addr().unwrap();
    let cdn_req_in = Arc::clone(&cdn_req);
    std::thread::spawn(move || {
        if let Ok((mut stream, _)) = cdn.accept() {
            let mut buf = [0; 2048];
            let n = stream.read(&mut buf).unwrap_or(0);
            *cdn_req_in.lock().unwrap() = String::from_utf8_lossy(&buf[..n]).into_owned();
            let _ = stream
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok");
        }
    });

    let origin = TcpListener::bind("127.0.0.1:0").unwrap();
    let origin_url = format!("http://{}", origin.local_addr().unwrap());
    let location = format!("http://{cdn_addr}/signed");
    let origin_req_in = Arc::clone(&origin_req);
    std::thread::spawn(move || {
        if let Ok((mut stream, _)) = origin.accept() {
            let mut buf = [0; 2048];
            let n = stream.read(&mut buf).unwrap_or(0);
            *origin_req_in.lock().unwrap() = String::from_utf8_lossy(&buf[..n]).into_owned();
            let reply = format!(
                "HTTP/1.1 303 See Other\r\nLocation: {location}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            );
            let _ = stream.write_all(reply.as_bytes());
        }
    });

    let jira = Jira::with_pool(
        &origin_url,
        Login {
            email: "a@b.c".into(),
            token: "secret-jira".into(),
        },
        Jira::pool_for(&origin_url),
    )
    .unwrap();
    assert_eq!(jira.bytes("/content/1").unwrap(), b"ok");

    let origin_headers = origin_req.lock().unwrap().to_ascii_lowercase();
    let cdn_headers = cdn_req.lock().unwrap().to_ascii_lowercase();
    assert!(origin_headers.contains("authorization: basic "));
    assert!(!cdn_headers.contains("authorization:"));
}

#[test]
fn jira_bytes_rejects_remote_http_redirect() {
    use std::io::{Read, Write};
    use std::net::TcpListener;

    let origin = TcpListener::bind("127.0.0.1:0").unwrap();
    let origin_url = format!("http://{}", origin.local_addr().unwrap());
    std::thread::spawn(move || {
        if let Ok((mut stream, _)) = origin.accept() {
            let _ = stream.read(&mut [0; 2048]);
            let _ = stream.write_all(
                b"HTTP/1.1 303 See Other\r\nLocation: http://192.0.2.1/file\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            );
        }
    });

    let jira = Jira::with_pool(
        &origin_url,
        Login {
            email: "a@b.c".into(),
            token: "t".into(),
        },
        Jira::pool_for(&origin_url),
    )
    .unwrap();
    let err = jira.bytes("/start").unwrap_err();
    assert!(
        matches!(
            err,
            Fail::Failed {
                status: Some(303),
                ref line,
            } if line.contains("non-HTTPS")
        ),
        "{err:?}"
    );
}

#[test]
fn jira_bytes_rejects_redirect_loop() {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicUsize, Ordering};

    let origin = TcpListener::bind("127.0.0.1:0").unwrap();
    let origin_url = format!("http://{}", origin.local_addr().unwrap());
    let hits = Arc::new(AtomicUsize::new(0));
    let hits_in = Arc::clone(&hits);
    std::thread::spawn(move || {
        for mut stream in origin.incoming().flatten() {
            hits_in.fetch_add(1, Ordering::SeqCst);
            let _ = stream.read(&mut [0; 2048]);
            let _ = stream.write_all(
                b"HTTP/1.1 303 See Other\r\nLocation: /loop\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            );
        }
    });

    let jira = Jira::with_pool(
        &origin_url,
        Login {
            email: "a@b.c".into(),
            token: "t".into(),
        },
        Jira::pool_for(&origin_url),
    )
    .unwrap();
    let err = jira.bytes("/loop").unwrap_err();
    assert!(
        matches!(
            err,
            Fail::Failed {
                status: Some(303),
                ref line,
            } if line.contains("too many redirects")
        ),
        "{err:?}"
    );
    assert_eq!(hits.load(Ordering::SeqCst), MAX_REDIRECTS + 1);
}

#[test]
fn jira_bytes_enforces_download_limit_on_redirected_body() {
    use std::io::{Read, Write};
    use std::net::TcpListener;

    let target = TcpListener::bind("127.0.0.1:0").unwrap();
    let target_addr = target.local_addr().unwrap();
    let oversize = httpbody::DOWNLOAD_LIMIT + 1;
    std::thread::spawn(move || {
        if let Ok((mut stream, _)) = target.accept() {
            let _ = stream.read(&mut [0; 2048]);
            let head = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {oversize}\r\nConnection: close\r\n\r\n"
            );
            let _ = stream.write_all(head.as_bytes());
        }
    });

    let origin = TcpListener::bind("127.0.0.1:0").unwrap();
    let origin_url = format!("http://{}", origin.local_addr().unwrap());
    let location = format!("http://{target_addr}/huge");
    std::thread::spawn(move || {
        if let Ok((mut stream, _)) = origin.accept() {
            let _ = stream.read(&mut [0; 2048]);
            let reply = format!(
                "HTTP/1.1 303 See Other\r\nLocation: {location}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            );
            let _ = stream.write_all(reply.as_bytes());
        }
    });

    let jira = Jira::with_pool(
        &origin_url,
        Login {
            email: "a@b.c".into(),
            token: "t".into(),
        },
        Jira::pool_for(&origin_url),
    )
    .unwrap();
    let err = jira.bytes("/big").unwrap_err();
    assert!(
        matches!(
            err,
            Fail::Failed {
                status: Some(200),
                ref line,
            } if line.contains("exceeded")
        ),
        "{err:?}"
    );
}
