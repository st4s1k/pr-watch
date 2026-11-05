//! Health in Rust, part 3, end to end: `prw serve` runs as a program with the fake gh and the fake claude. The stream
//! sends the `session` slice (a reviewing card's lock moves in place) and the `errors` slice (the toast of a new
//! error); /api/status carries the toasts (`notices`) and /api/activity the week's line per kind and model (`models`).
use crate::common;

use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};

use common::reviewsworld::{check, github, CONFIG, T1};
use common::server::Server;
use common::usageworld::plant_log;
use common::{tag_env, World};
use serde_json::{json, Value};

const SESSION: &str = "review-orders-201";

fn serve(w: &World) -> Server {
    let (args, log) = (w.log("rev-args"), w.log("rev"));
    let notify = w.log("notified");
    let mut env = tag_env(&args, &log).to_vec();
    env.extend([
        ("PRW_NOW", T1),
        ("PRW_ZONE_OFFSET_MINUTES", "0"),
        ("PRW_NOTIFY_LOG", notify.to_str().unwrap()),
    ]);
    Server::start(&w.s, &env)
}

fn get(server: &Server, path: &str) -> Value {
    let said = server.api("GET", path, &json!({}));
    assert_eq!(said.code, 200, "{path}: {}", said.body);
    said.json()
}

/// A word `prw` runs at T1, as the review session's Claude when `session` is given.
fn prw(w: &World, session: &str, words: &[&str]) {
    *w.now.borrow_mut() = T1.into();
    let notify = w.log("notified");
    let mut env = vec![("PRW_NOTIFY_LOG", notify.to_str().unwrap())];
    if !session.is_empty() {
        env.push(("PR_WATCH_BACKGROUND", session));
    }
    let run = w.run(&env, "", words);
    assert_eq!(run.code, 0, "{words:?}: {}", run.err);
}

/// The page's stream, open.
struct Events {
    stream: TcpStream,
    seen: String,
}

impl Events {
    fn open(server: &Server) -> Events {
        let mut stream = TcpStream::connect(format!("127.0.0.1:{}", server.port)).unwrap();
        let ask = format!(
            "GET /api/stream?t={} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n\r\n",
            server.token, server.port
        );
        stream.write_all(ask.as_bytes()).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_millis(200)))
            .unwrap();
        let mut events = Events {
            stream,
            seen: String::new(),
        };
        events.until(|seen| seen.contains(": open"));
        events
    }

    fn until(&mut self, done: impl Fn(&str) -> bool) {
        let ends = Instant::now() + Duration::from_secs(10);
        let mut chunk = [0u8; 4096];
        while !done(&self.seen) {
            assert!(Instant::now() < ends, "not in the stream: {:?}", self.seen);
            if let Ok(n) = self.stream.read(&mut chunk) {
                self.seen.push_str(&String::from_utf8_lossy(&chunk[..n]));
            }
        }
    }

    /// The first event of `kind` that came, waiting up to 10 s.
    fn of_kind(&mut self, kind: &str) -> Value {
        self.of_kind_where(kind, |_| true)
    }

    /// The first event of `kind` that `fits`, waiting up to 10 s.
    fn of_kind_where(&mut self, kind: &str, fits: impl Fn(&Value) -> bool) -> Value {
        let find = |seen: &str| {
            seen.lines()
                .filter_map(|line| line.strip_prefix("data: "))
                .filter_map(|data| serde_json::from_str::<Value>(data).ok())
                .find(|event| event["kind"] == kind && fits(event))
        };
        self.until(|seen| find(seen).is_some());
        find(&self.seen).unwrap()
    }
}

#[test]
fn the_stream_moves_a_reviewing_lock_and_toasts_a_new_error_and_activity_counts_each_model() {
    let w = World::new(CONFIG);
    github(&w);
    check(&w, T1);
    let server = serve(&w);
    let mut events = Events::open(&server);

    // the pass says its step: the card's lock comes in the stream, for the page to put in place
    prw(&w, SESSION, &["review", "start-pass", "orders", "201"]);
    prw(
        &w,
        SESSION,
        &[
            "review",
            "heartbeat",
            "orders",
            "201",
            "--step",
            "2",
            "--detail",
            "reading the ticket",
        ],
    );
    let session = events.of_kind_where("session", |event| {
        event["cards"]["orders#201"]["lock"]["detail"] == "reading the ticket"
    });
    assert_eq!(session["running"], json!(["orders#201"]), "{session}");
    let card = &session["cards"]["orders#201"];
    assert_eq!(card["lock"]["detail"], "reading the ticket", "{session}");
    assert!(card["reason"].is_string(), "{session}");

    // a new error: its toast comes in the stream, and /api/status has it for a page that opens now
    prw(&w, "", &["report", "something broke"]);
    let errors = events.of_kind("errors");
    assert_eq!(errors["errors"], json!({"open": 1, "worst": "error"}));
    let notices = errors["notices"].as_array().unwrap();
    assert_eq!(notices.len(), 1, "{errors}");
    assert_eq!(
        (notices[0]["text"].as_str(), notices[0]["notice"].as_str()),
        (Some("something broke"), Some("failing"))
    );
    assert_eq!(notices[0]["at"], T1);
    let state = get(&server, "/api/status");
    assert_eq!(state["notices"], errors["notices"]);
    assert_eq!(state["errors"], errors["errors"]);

    // Activity's week: the pass's line, its model and use from its Claude Code log (740 output tokens: 3700 units)
    let claude = w.session(SESSION).expect("the review session")["claude"]
        .as_str()
        .unwrap()
        .to_string();
    plant_log(&w, &claude, 740);
    let sheet = get(&server, "/api/activity");
    assert_eq!(
        sheet["models"],
        json!([{"kind": "review", "label": "Reviews", "model": "Opus", "passes": 1, "found": null,
            "missed": null, "units": 3700, "share": 100}])
    );
    server.stop();
}
