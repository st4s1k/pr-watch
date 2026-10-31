//! The htmx pages end to end (part 1 of the first run, Settings and install): Settings' 14 sections with their Advanced
//! folds, the templates from their folder and from the packed copy, the live reload and the page's small memory.
//! `prw` runs as a program in the testkit's sandbox; the test speaks plain HTTP to it.
mod common;

use std::fs;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use common::server::{request, Reply, Server};
use common::PRW;
use serde_json::json;
use testkit::Sandbox;

const LIVE: &str = "/_tower-livereload/event-stream";
const FORM: (&str, &str) = ("Content-Type", "application/x-www-form-urlencoded");

/// Each section's key with how many names show first and how many sit under its Advanced fold.
const SECTIONS: [(&str, usize, usize); 14] = [
    ("general", 2, 3),
    ("github", 3, 0),
    ("checking", 3, 2),
    ("automation", 7, 6),
    ("reviews", 3, 9),
    ("usage", 3, 1),
    ("mine", 1, 0),
    ("tickets", 0, 4),
    ("repos", 5, 1),
    ("jira", 2, 1),
    ("updates", 1, 3),
    ("claude", 0, 0),
    ("phone", 1, 0),
    ("advanced", 1, 0),
];

fn templates() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../features/pages/templates")
}

/// A copy of the templates folder in the sandbox, which a test may edit.
fn copy_of_templates(s: &Sandbox) -> PathBuf {
    let copy = s.home().join("templates");
    fs::create_dir_all(&copy).unwrap();
    for entry in fs::read_dir(templates()).unwrap() {
        let entry = entry.unwrap();
        fs::copy(entry.path(), copy.join(entry.file_name())).unwrap();
    }
    copy
}

fn page(server: &Server, path: &str) -> Reply {
    server.get(&format!(
        "{path}{}t={}",
        common::server::join(path),
        server.token
    ))
}

/// A fold's toggle as htmx sends it: a form post from the page's own origin.
fn toggle(server: &Server, section: &str, open: &str) -> Reply {
    let origin = format!("http://127.0.0.1:{}", server.port);
    let path = format!("/settings/{section}/fold?t={}", server.token);
    let headers = [("Origin", origin.as_str()), ("HX-Request", "true"), FORM];
    server.ask("POST", &path, &headers, &format!("open={open}"))
}

/// The names a section shows before its Advanced fold, and those inside it (a line that waits for Jira is not one).
fn names(html: &str) -> (Vec<String>, Vec<String>) {
    let items = |part: &str| -> Vec<String> {
        part.split("<div class=\"field")
            .skip(1)
            .filter(|field| !field.starts_with(" jira-line"))
            .filter_map(|field| field.split("data-name=\"").nth(1))
            .map(|name| name.split('"').next().unwrap().to_string())
            .collect()
    };
    match html.split_once("<details class=\"advanced\"") {
        Some((first, fold)) => (items(first), items(fold)),
        None => (items(html), vec![]),
    }
}

fn is_open(html: &str) -> bool {
    html.split_once("<details class=\"advanced\"")
        .is_some_and(|(_, fold)| fold.split('>').next().unwrap().contains(" open"))
}

#[test]
fn settings_has_14_sections_with_their_advanced_folds_and_the_fold_is_remembered() {
    let s = Sandbox::new(PRW);
    let server = Server::start(&s, &[]);

    let mut shown = 0;
    for (key, first, advanced) in SECTIONS {
        let reply = page(&server, &format!("/settings/{key}"));
        assert_eq!(reply.code, 200, "{key}: {}", reply.body);
        let (outside, inside) = names(&reply.body);
        assert_eq!((outside.len(), inside.len()), (first, advanced), "{key}");
        shown += outside.len();
        assert!(!is_open(&reply.body), "{key}: a fold is closed at first");
        assert!(reply.body.contains(&format!(r#"id="section-{key}""#)));
        assert!(!reply.body.contains("localStorage"), "{key}");
    }
    assert_eq!(
        shown, 32,
        "39 names less the six that come with later parts (Jira's two and Claude Code's four), 38 less those"
    );
    let tour = page(&server, "/settings/reviews").body;
    assert!(tour.contains(r#"id="advanced-reviews""#));
    assert_eq!(page(&server, "/settings/nowhere").code, 404);
    assert_eq!(page(&server, "/settings").code, 303);

    // The toggle opens it, the next GET renders it open, a second request closes it.
    let opened = toggle(&server, "reviews", "1");
    assert_eq!(opened.code, 200, "{}", opened.body);
    assert!(opened.body.contains(r#""open": "0""#), "{}", opened.body);
    assert!(is_open(&page(&server, "/settings/reviews").body));
    assert!(!is_open(&page(&server, "/settings/general").body));
    assert_eq!(toggle(&server, "reviews", "maybe").code, 400);
    assert_eq!(toggle(&server, "nowhere", "1").code, 404);
    // It is the same on the phone's address, and it is still open after prw serve stops and starts again.
    server.stop();
    let server = Server::start(&s, &[]);
    assert!(is_open(&page(&server, "/settings/reviews").body));
    assert_eq!(toggle(&server, "reviews", "0").code, 200);
    assert!(!is_open(&page(&server, "/settings/reviews").body));
    assert_eq!(toggle(&server, "reviews", "1").code, 200);
    let origin = [("Origin", "http://evil.example"), FORM];
    let path = format!("/settings/reviews/fold?t={}", server.token);
    assert_eq!(server.ask("POST", &path, &origin, "open=0").code, 403);
    server.stop();
    phone_sees_it_open(&s);
}

/// The phone's listener (::1 stands for the computer's address here) shows the fold the Mac opened.
fn phone_sees_it_open(s: &Sandbox) {
    let network = s.state().join("network.json");
    fs::write(
        &network,
        r#"{"ip": "::1", "cidr": "::1/128", "kind": "Wi-Fi", "local_name": ""}"#,
    )
    .unwrap();
    let net = network.to_string_lossy().into_owned();
    let env = [
        ("PRW_NETWORK", net.as_str()),
        ("PRW_PHONE_CLIENTS", "::1/128"),
    ];
    let server = Server::start(s, &env);
    let on = server.api("POST", "/api/phone", &json!({"on": true}));
    assert_eq!(on.code, 200, "{}", on.body);
    let to = format!("[::1]:{}", server.port);
    let path = format!("/settings/reviews?t={}", server.token);
    let reply = request(&to, &to, "GET", &path, &[], "");
    assert_eq!(reply.code, 200, "{}", reply.body);
    assert!(is_open(&reply.body), "the phone shares the Mac's memory");
    server.stop();
}

/// The live reload's stream, read without the token: its first line, then what comes after `change` ran.
fn stream_after(server: &Server, change: impl FnOnce()) -> String {
    let mut stream = TcpStream::connect(format!("127.0.0.1:{}", server.port)).unwrap();
    let host = format!("127.0.0.1:{}", server.port);
    write!(stream, "GET {LIVE} HTTP/1.1\r\nHost: {host}\r\n\r\n").unwrap();
    stream
        .set_read_timeout(Some(Duration::from_millis(200)))
        .unwrap();
    let mut seen = String::new();
    let mut changed = Some(change);
    let ends = Instant::now() + Duration::from_secs(8);
    while Instant::now() < ends && !seen.contains("event: reload") {
        let mut chunk = [0u8; 1024];
        if let Ok(n) = stream.read(&mut chunk) {
            seen.push_str(&String::from_utf8_lossy(&chunk[..n]));
        }
        if seen.contains("event: init") {
            if let Some(change) = changed.take() {
                change();
            }
        }
    }
    seen
}

#[test]
fn templates_from_the_folder_the_packed_copy_and_the_live_reload() {
    let s = Sandbox::new(PRW);
    let copy = copy_of_templates(&s);
    let folder = copy.to_string_lossy().into_owned();
    let server = Server::start(&s, &[("PRW_TEMPLATES", &folder)]);

    // From the folder: the page carries the live reload's script; a template edited in the copy shows on the next
    // request with no restart, and the stream says "reload" once.
    let before = page(&server, "/settings/general").body;
    assert!(before.contains("data-event-stream"), "a folder is watched");
    assert!(!before.contains("<h1>Edited"));
    let reload = stream_after(&server, || {
        let file = copy.join("settings_main.html");
        let text = fs::read_to_string(&file).unwrap();
        fs::write(&file, text.replace("<h1>", "<h1>Edited ")).unwrap();
    });
    assert!(reload.contains("event: reload"), "{reload}");
    assert!(page(&server, "/settings/general")
        .body
        .contains("<h1>Edited General"));
    // An htmx answer carries no script; the old page has none either.
    assert!(!toggle(&server, "general", "1")
        .body
        .contains("tower-livereload"));
    assert!(!page(&server, "/").body.contains("tower-livereload"));

    // A name the code does not give fails the render, never a blank.
    let file = copy.join("settings.html");
    let text = fs::read_to_string(&file).unwrap();
    fs::write(&file, text.replace("Take the tour", "{{ nothere }}")).unwrap();
    std::thread::sleep(Duration::from_millis(800));
    let typo = page(&server, "/settings/general");
    assert_eq!(typo.code, 500, "{}", typo.body);
    assert!(typo.body.contains("nothere"), "{}", typo.body);
    server.stop();

    // The packed copy: the same pages, no live-reload script, no stream.
    let server = Server::start(&s, &[("PRW_TEMPLATES", "embedded")]);
    for (key, first, advanced) in SECTIONS {
        let reply = page(&server, &format!("/settings/{key}"));
        assert_eq!(reply.code, 200, "{key}: {}", reply.body);
        let (outside, inside) = names(&reply.body);
        assert_eq!((outside.len(), inside.len()), (first, advanced), "{key}");
        assert!(!reply.body.contains("tower-livereload"), "{key}");
        assert!(!reply.body.contains("data-event-stream"), "{key}");
    }
    assert_eq!(server.get(LIVE).code, 403, "no stream without a folder");
    assert_eq!(page(&server, "/vendor/htmx.js").code, 200);
    server.stop();
}
