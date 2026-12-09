use super::*;
use prw_action::action::ButtonWord;
use prw_window::activity::ActivityKind;
use prw_window::logs::{LogName, Which};
use prw_window::minepress::MinePress;
use prw_window::wake::Wake;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::thread::JoinHandle;
use std::time::Duration;

fn served(state_dir: StateDir) -> Served {
    Served {
        state_dir,
        wake: Wake::default(),
    }
}

struct Answering {
    state_dir: StateDir,
    folder: PathBuf,
    handle: JoinHandle<String>,
}

impl Answering {
    fn new(name: &str, status: &'static str, body: &'static str) -> Self {
        let folder = std::env::temp_dir().join(format!("prw-window-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let state_dir = StateDir::new(folder.clone());
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        {
            let conn = prw_store::store::open(&state_dir.db()).unwrap();
            prw_store::keep::Keep::on(&conn)
                .serve_put("port", &port.to_string())
                .unwrap();
            prw_store::keep::Keep::on(&conn)
                .serve_put("token", "tok")
                .unwrap();
        }
        let handle = std::thread::spawn(move || {
            let _ = listener.accept().unwrap();
            let (mut stream, _) = listener.accept().unwrap();
            let request = Self::read_request(&mut stream);
            let reply = format!(
                "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            );
            stream.write_all(reply.as_bytes()).unwrap();
            request
        });
        Answering {
            state_dir,
            folder,
            handle,
        }
    }

    fn read_request(stream: &mut std::net::TcpStream) -> String {
        let mut request = Vec::new();
        let mut buf = [0u8; 512];
        loop {
            let read = stream.read(&mut buf).unwrap();
            request.extend_from_slice(&buf[..read]);
            let text = String::from_utf8_lossy(&request).to_string();
            let Some((head, body)) = text.split_once("\r\n\r\n") else {
                if read == 0 {
                    return text;
                }
                continue;
            };
            let length = head
                .lines()
                .find_map(|line| {
                    let line = line.to_lowercase();
                    line.strip_prefix("content-length:")
                        .and_then(|value| value.trim().parse::<usize>().ok())
                })
                .unwrap_or(0);
            if read == 0 || body.len() >= length {
                return text;
            }
        }
    }

    fn finish(self) -> String {
        let request = self.handle.join().unwrap();
        std::fs::remove_dir_all(&self.folder).unwrap();
        request
    }
}

#[test]
fn check_now_answers_why_it_could_not_when_no_serve_runs() {
    let folder = std::env::temp_dir().join(format!("prw-window-words-{}", std::process::id()));
    let said = served(StateDir::new(folder.clone()))
        .check_now()
        .recv()
        .unwrap();
    assert_eq!(said, Err("prw serve is not running".into()));
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn an_answer_of_the_door_wakes_the_window() {
    let folder = std::env::temp_dir().join(format!("prw-window-wakes-{}", std::process::id()));
    let (woken, wake_came) = std::sync::mpsc::channel();
    let door = Served {
        state_dir: StateDir::new(folder.clone()),
        wake: Wake::new(move || {
            let _ = woken.send(());
        }),
    };
    let answer = door.check_now();
    wake_came.recv_timeout(Duration::from_secs(10)).unwrap();
    assert_eq!(
        answer.try_recv().unwrap(),
        Err("prw serve is not running".into())
    );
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
        number: prw_types::PrNumber::new(167),
    });
    assert_eq!(path, "/api/action");
    assert_eq!(
        body,
        json!({"action": "thread-tell", "repo": "orders", "pr": 167, "do": "start"})
    );
}

#[test]
fn a_press_of_a_my_prs_card_posts_the_pages_own_request() {
    let press = |press| CardAction::Mine {
        key: "orders#167".into(),
        repo: "orders".into(),
        number: prw_types::PrNumber::new(167),
        press,
    };
    let (path, body) = Served::request(press(MinePress::Send {
        id: Some("f1".into()),
    }));
    assert_eq!(path, "/api/action");
    assert_eq!(
        body,
        json!({"action": "thread-send", "repo": "orders", "pr": 167, "id": "f1"})
    );
    let (path, body) = Served::request(press(MinePress::TeamPost {
        id: "PRRT_1".into(),
    }));
    assert_eq!(path, "/api/teamcomments/post");
    assert_eq!(body, json!({"repo": "orders", "pr": 167, "id": "PRRT_1"}));
}

#[test]
fn a_repos_auto_review_switch_posts_the_repo_word_of_its_state() {
    for (on, word) in [
        (true, "repo-auto-review-on"),
        (false, "repo-auto-review-off"),
    ] {
        let (path, body) = Served::request(CardAction::RepoAutoReview {
            repo: "acme/orders".into(),
            on,
        });
        assert_eq!(path, "/api/action");
        assert_eq!(body, json!({"action": word, "repo": "acme/orders"}));
    }
}

#[test]
fn reviews_asks_for_the_bands() {
    let serving = Answering::new(
        "reviews",
        "200 OK",
        r#"{"band":{"bands":[{"name":"author","title":"Author's turn","count":1,"said":"nothing needs you","empty":"","folded":false,"rows":[{"key":"api#212","repo":"api","number":212,"title":"Cancel an order","url":"https://github.com/acme/api/pull/212","author":"lena","authorName":"Lena Kim","lines":40,"mark":"fix","words":"CI is red","tone":"","at":"2026-11-23T11:00:00Z","old":false,"checks":"red"}]}],"loading":null,"none":null},"cover":null}"#,
    );
    let answer = served(serving.state_dir.clone())
        .reviews()
        .recv()
        .unwrap()
        .unwrap();
    let request = serving.finish();
    assert!(request.starts_with("GET /api/reviews"), "{request}");
    assert_eq!(answer.count(), 1);
    let row = &answer.band.bands[0].rows[0];
    assert_eq!(
        (row.key.as_str(), row.number),
        ("api#212", prw_types::PrNumber::new(212))
    );
    assert_eq!(row.mark, prw_window::reviews::RowKind::Fix);
}

#[test]
fn queue_reads_api_queue() {
    let serving = Answering::new(
        "queue",
        "200 OK",
        r#"{"queues":[{"name":"prs","title":"PR reviews","workers":{"words":"2 workers · 1 busy","tip":"hover"},"empty":null,"bar":{"words":"PR reviews: 1 running, 2 workers","tone":"blue"},"rows":[{"key":"web#77","repo":"web","number":77,"mine":false,"stub":false,"mark":"running","place":"","what":"web #77 · 120 lines","why":"Reviewing now","tone":"muted","next":[],"held":null,"presses":[{"do":"review-pause","words":"Pause","tip":"Pause it"}],"opens":"reviews"}]},{"name":"mine","title":"My PRs","workers":{"words":"1 worker · 0 busy","tip":""},"empty":"Nothing queued","bar":{"words":"My PRs: idle, 1 worker","tone":"muted"},"rows":[]}],"notes":["4 of 10 passes today"]}"#,
    );
    let answer = served(serving.state_dir.clone())
        .queue()
        .recv()
        .unwrap()
        .unwrap();
    let request = serving.finish();
    assert!(request.starts_with("GET /api/queue"), "{request}");
    assert_eq!(answer.queues.len(), 2);
    let row = &answer.queues[0].rows[0];
    assert_eq!(
        (row.key.as_str(), row.number),
        ("web#77", prw_types::PrNumber::new(77))
    );
    assert_eq!(row.mark, prw_window::queue::QueueMark::Running);
    assert_eq!(row.opens, Some(prw_window::queue::QueueOpens::Reviews));
    assert_eq!(row.presses[0].word, "review-pause");
    assert_eq!(answer.queues[1].empty.as_deref(), Some("Nothing queued"));
    assert_eq!(answer.notes, ["4 of 10 passes today"]);
}

#[test]
fn usage_reads_api_usage_and_a_limit_is_saved_through_the_settings_door() {
    let serving = Answering::new(
        "usage",
        "200 OK",
        r#"{"ok":true,"read":true,"lines":["PR Watch: about 12 % of your week on this Mac"],"kinds":[{"label":"Reviews","facts":"1 pass · Opus","share":"12 %"}],"failed":null,"spend":"Spend less","limits":{"week":20,"window":null,"stop_week":90,"stop_window":90,"resume":true,"gap":2.4,"resumeAt":4.1,"shares":[5,10,20,30,50],"stops":[70,80,90],"gaps":{"5":0.2}},"head":"PR Watch: week 12 % of its 20 %","waits":"","chart":{"week":{"name":"Week","ymin":0,"ymax":20,"yticks":[0,10,20],"xticks":[{"x":0.0,"label":"Sun"}],"budget":[[0.0,0.0],[100.0,20.0]],"used":[[0.0,0.0],[23.1,6.4]],"resume":null,"zig":null,"now":[23.1,6.4],"rings":[{"x":27.0,"y":7.7,"kind":"pause"}],"out":null,"catch":{"x":40.0,"y":6.4,"time":"Tue 09:10"},"texts":["catches up"]},"day":{"name":"Day"}}}"#,
    );
    let answer = served(serving.state_dir.clone())
        .usage()
        .recv()
        .unwrap()
        .unwrap();
    let request = serving.finish();
    assert!(request.starts_with("GET /api/usage"), "{request}");
    assert!(answer.ok && answer.read);
    assert_eq!(answer.kinds[0].share, "12 %");
    assert_eq!(answer.limits.week, Some(20.0));
    assert_eq!(answer.limits.window, None);
    assert_eq!(answer.limits.shares, [5, 10, 20, 30, 50]);
    assert_eq!(answer.limits.stops, [70, 80, 90]);
    let week = answer.chart.expect("the chart").week;
    assert_eq!(week.budget[1], [100.0, 20.0]);
    assert_eq!(week.rings[0].kind, "pause");
    assert_eq!(week.catch.map(|mark| mark.time), Some("Tue 09:10".into()));

    let serving = Answering::new("usage-save", "200 OK", r#"{"ok":true,"message":"Saved."}"#);
    let said = served(serving.state_dir.clone())
        .set_setting("usage.week".into(), "30".into())
        .recv()
        .unwrap();
    let request = serving.finish();
    assert_eq!(said, Ok("Saved.".to_string()));
    assert!(request.starts_with("POST /api/settings/set"), "{request}");
    let sent = request.split("\r\n\r\n").nth(1).unwrap();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(sent).unwrap(),
        json!({"key": "usage.week", "value": "30"})
    );
}

#[test]
fn stop_ticket_posts_key_and_version() {
    let serving = Answering::new(
        "stop-ticket",
        "200 OK",
        r#"{"ok":true,"message":"stopped"}"#,
    );
    let said = served(serving.state_dir.clone())
        .card_action(CardAction::Ticket {
            key: "API-191".into(),
            version: "1.4".into(),
            press: TicketPress::Stop,
        })
        .recv()
        .unwrap();
    let request = serving.finish();
    assert_eq!(said, Ok("stopped".to_string()));
    assert!(
        request.starts_with("POST /api/tickets/stop?"),
        "the page's own Stop: {request}"
    );
    assert!(
        request.ends_with(r#"{"key":"API-191","version":"1.4"}"#),
        "{request}"
    );
}

#[test]
fn a_session_press_posts_the_page_body() {
    let id = "review-api-212";
    let table = [
        (
            "review-stop",
            "/api/action",
            json!({"action": "review-stop", "repo": "api", "pr": 212}),
        ),
        (
            "review-close",
            "/api/action",
            json!({"action": "review-close", "repo": "api", "pr": 212}),
        ),
        ("export", "/api/terminal/export", json!({"session": id})),
        (
            "end-rogue",
            "/api/action",
            json!({"action": "end-rogue", "id": id}),
        ),
        (
            "session-end",
            "/api/action",
            json!({"action": "session-end", "id": id}),
        ),
        (
            "pr-stop",
            "/api/action",
            json!({"action": "pr-stop", "repo": "api", "pr": 212}),
        ),
        ("ticket-stop", "/api/tickets/stop", json!({"key": "API-12"})),
    ];
    for (word, address, body) in table {
        let sent = Served::request(CardAction::Session {
            id: id.into(),
            repo: Some("api".into()),
            pr: Some(prw_types::PrNumber::new(212)),
            key: "API-12@api".into(),
            word: word.into(),
        });
        assert_eq!(sent, (address, body), "{word}");
    }
}

#[test]
fn each_ticket_press_posts_to_its_address() {
    let key = "API-191";
    let table = [
        (TicketPress::Stop, "/api/tickets/stop", json!({})),
        (
            TicketPress::Start { full: None },
            "/api/tickets/start",
            json!({}),
        ),
        (
            TicketPress::Start { full: Some(true) },
            "/api/tickets/start",
            json!({"full": true}),
        ),
        (
            TicketPress::Start { full: Some(false) },
            "/api/tickets/start",
            json!({"full": false}),
        ),
        (TicketPress::Unclaim, "/api/tickets/unclaim", json!({})),
        (TicketPress::Mine, "/api/tickets/mine", json!({})),
        (
            TicketPress::JiraMove {
                point: "review".into(),
                yes: true,
            },
            "/api/tickets/jiramove",
            json!({"point": "review", "yes": true}),
        ),
        (
            TicketPress::JiraMove {
                point: "review".into(),
                yes: false,
            },
            "/api/tickets/jiramove",
            json!({"point": "review", "yes": false}),
        ),
        (
            TicketPress::Auto { on: true },
            "/api/tickets/auto",
            json!({"on": true}),
        ),
        (
            TicketPress::Auto { on: false },
            "/api/tickets/auto",
            json!({"on": false}),
        ),
        (TicketPress::Build, "/api/tickets/build", json!({})),
        (
            TicketPress::Answer {
                text: "Both".into(),
            },
            "/api/tickets/answer",
            json!({"text": "Both"}),
        ),
        (
            TicketPress::Choose {
                id: "toolu_1".into(),
                question: 0,
                choice: 2,
            },
            "/api/tickets/choose",
            json!({"id": "toolu_1", "question": 0, "choice": 2}),
        ),
    ];
    for (press, address, more) in table {
        let (path, body) = Served::request(CardAction::Ticket {
            key: key.into(),
            version: "1.4".into(),
            press: press.clone(),
        });
        let mut expected = json!({"key": key, "version": "1.4"});
        expected
            .as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        assert_eq!((path, body), (address, expected), "{press:?}");
    }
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
    let serving = Answering::new(
        "set",
        "400 Bad Request",
        r#"{"ok":false,"message":"letters, digits, dots, dashes only"}"#,
    );
    let result = served(serving.state_dir.clone())
        .set_setting("label".into(), "bad!".into())
        .recv()
        .unwrap();
    serving.finish();
    assert_eq!(
        result,
        Err("letters, digits, dots, dashes only".to_string())
    );
}

#[test]
fn a_refused_jira_test_returns_its_error_message() {
    let serving = Answering::new(
        "jira-test",
        "400 Bad Request",
        r#"{"ok":false,"message":"HTTP 401: Jira refused this email and token."}"#,
    );
    let result = served(serving.state_dir.clone())
        .test_jira(
            "https://acme.atlassian.net".into(),
            "me@mail.test".into(),
            "tok".into(),
        )
        .recv()
        .unwrap();
    serving.finish();
    assert_eq!(
        result,
        Err("HTTP 401: Jira refused this email and token.".to_string())
    );
}

#[test]
fn an_answer_of_welcome_reads_as_its_rows() {
    let serving = Answering::new(
        "welcome",
        "200 OK",
        r#"{"rows":[{"key":"repo","title":"No repo is watched","say":"Add a repo.","button":"Add repo","link":"","after":""}]}"#,
    );
    let welcome = served(serving.state_dir.clone())
        .welcome()
        .recv()
        .unwrap()
        .unwrap();
    serving.finish();
    assert_eq!(welcome.rows.len(), 1);
    assert_eq!(welcome.rows[0].key, "repo");
    assert_eq!(welcome.rows[0].button, "Add repo");
}

#[test]
fn an_answer_of_tickets_reads_as_its_lines() {
    let serving = Answering::new(
        "tickets",
        "200 OK",
        r#"{"login":true,"groups":[{"rows":[{"key":"API-1","title":"A story","url":"https://j/browse/API-1","subtasks":[{"key":"API-2","title":"A subtask","url":"https://j/browse/API-2"}]}]}]}"#,
    );
    let tickets = served(serving.state_dir.clone())
        .tickets(TicketsRead::Kept)
        .recv()
        .unwrap()
        .unwrap();
    let request = serving.finish();
    assert!(request.starts_with("GET /api/tickets?"), "{request}");
    let lines = tickets.lines();
    let keys: Vec<&str> = lines.iter().map(|line| line.key.as_str()).collect();
    assert_eq!(keys, ["API-1", "API-2"], "a story and its subtask");
    assert_eq!(lines[1].url, "https://j/browse/API-2");
}

#[test]
fn opening_the_tab_and_the_round_arrow_post_their_own_reads() {
    let answer = r#"{"login":true,"groups":[]}"#;
    for (read, body) in [
        (TicketsRead::Opened, "{}"),
        (TicketsRead::Now, r#"{"now": true}"#),
    ] {
        let serving = Answering::new("tickets-read", "200 OK", answer);
        let tickets = served(serving.state_dir.clone())
            .tickets(read)
            .recv()
            .unwrap()
            .unwrap();
        let request = serving.finish();
        assert!(
            tickets.login,
            "{read:?}: the tab's answer reads without an ok"
        );
        assert!(
            request.starts_with("POST /api/tickets/read?"),
            "{read:?}: {request}"
        );
        assert!(request.ends_with(body), "{read:?}: {request}");
    }
}

#[test]
fn a_failed_answer_of_tickets_says_why() {
    let serving = Answering::new(
        "tickets-failed",
        "200 OK",
        r#"{"ok":false,"message":"database is locked"}"#,
    );
    let why = served(serving.state_dir.clone())
        .tickets(TicketsRead::Kept)
        .recv()
        .unwrap()
        .unwrap_err();
    serving.finish();
    assert!(why.contains("database is locked"), "the why is told: {why}");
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

#[test]
fn errors_reads_api_errors() {
    let serving = Answering::new(
        "errors",
        "200 OK",
        r#"{"ok":true,"message":null,"summary":{"open":1,"worst":"error"},"path":"/state/db","errors":[{"id":"e1","source":"loop","severity":"error","message":"A check failed","fixHint":null,"link":null,"count":1,"firstSeen":"2026-11-23T14:41:00Z","lastSeen":"2026-11-23T14:41:00Z","recoveredAt":null,"acknowledged":false,"acknowledgedAt":null,"resolved":false,"times":"once · 14:41","text":"loop error A check failed"}]}"#,
    );
    let answer = served(serving.state_dir.clone())
        .errors()
        .recv()
        .unwrap()
        .unwrap();
    let request = serving.finish();
    assert!(request.starts_with("GET /api/errors?"), "{request}");
    assert_eq!(answer.summary.open, 1);
    assert_eq!(answer.errors[0].message, "A check failed");
    assert_eq!(answer.errors[0].times, "once · 14:41");
    assert!(!answer.errors[0].resolved);
}

#[test]
fn acknowledge_posts_ids_or_all() {
    for (which, body) in [
        (Acknowledge::All, r#"{"all":true}"#),
        (
            Acknowledge::These(vec!["e1".into(), "e2".into()]),
            r#"{"ids":["e1","e2"]}"#,
        ),
    ] {
        let serving = Answering::new(
            "acknowledge",
            "200 OK",
            r#"{"ok":true,"message":"Acknowledged 2 errors","errors":[]}"#,
        );
        let said = served(serving.state_dir.clone())
            .acknowledge_errors(which.clone())
            .recv()
            .unwrap();
        let request = serving.finish();
        assert_eq!(said, Ok("Acknowledged 2 errors".to_string()), "{which:?}");
        assert!(
            request.starts_with("POST /api/errors/acknowledge?"),
            "{which:?}: {request}"
        );
        assert!(request.ends_with(body), "{which:?}: {request}");
    }
}

#[test]
fn health_fresh_asks_with_fresh_1() {
    for (fresh, address) in [
        (false, "GET /api/health?t=tok"),
        (true, "GET /api/health?fresh=1&t=tok"),
    ] {
        let serving = Answering::new(
            "health",
            "200 OK",
            r#"{"ok":true,"green":true,"at":"2026-11-23T14:41:00Z","checks":[{"id":"gh","level":"green","name":"GitHub","text":"ok","fix":""}],"problems":[]}"#,
        );
        let health = served(serving.state_dir.clone())
            .health(fresh)
            .recv()
            .unwrap()
            .unwrap();
        let request = serving.finish();
        assert!(request.starts_with(address), "fresh {fresh}: {request}");
        assert_eq!(health.checks.len(), 1);
        assert_eq!(health.checks[0].name, "GitHub");
    }
}

#[test]
fn an_answer_of_health_without_checks_is_no_answer() {
    let serving = Answering::new(
        "health-none",
        "200 OK",
        r#"{"ok":true,"at":"2026-11-23T14:41:00Z"}"#,
    );
    let answer = served(serving.state_dir.clone())
        .health(false)
        .recv()
        .unwrap();
    serving.finish();
    assert!(answer.is_err(), "no checks: no answer");
}

#[test]
fn reveal_posts_its_action_word() {
    for (reveal, word) in [
        (Reveal::Logs, ButtonWord::RevealLogs.as_str()),
        (Reveal::SupportBundle, ButtonWord::SupportBundle.as_str()),
    ] {
        let serving = Answering::new(
            "reveal",
            "200 OK",
            r#"{"ok":true,"message":"Shown in Finder"}"#,
        );
        let said = served(serving.state_dir.clone())
            .reveal(reveal)
            .recv()
            .unwrap();
        let request = serving.finish();
        assert_eq!(said, Ok("Shown in Finder".to_string()), "{word}");
        assert!(
            request.starts_with("POST /api/action?"),
            "{word}: {request}"
        );
        assert!(
            request.ends_with(&format!(r#"{{"action":"{word}"}}"#)),
            "{word}: {request}"
        );
    }
}

#[test]
fn activity_asks_kind_repo_and_page() {
    let serving = Answering::new(
        "activity",
        "200 OK",
        r#"{"items":[{"at":"2026-11-23T14:30:00Z","kind":"review","repo":"api","number":215,"text":"api #215: review pass","detail":"a line","url":"https://github.com/acme/api/pull/215"}],"page":2,"pages":3,"total":120,"kinds":{"review":90,"update":4},"repos":["api"],"path":"/state","models":[{"label":"Your private recheck","model":"Sonnet","facts":"1 pass"}]}"#,
    );
    let ask = ActivityAsk {
        kind: Some(ActivityKind::Review),
        repo: Some("acme/api".into()),
        page: 2,
    };
    let answer = served(serving.state_dir.clone())
        .activity(ask)
        .recv()
        .unwrap()
        .unwrap();
    let request = serving.finish();
    assert!(
        request.starts_with("GET /api/activity?kind=review&repo=acme%2Fapi&page=2&t="),
        "{request}"
    );
    assert_eq!((answer.page, answer.pages, answer.total), (2, 3, 120));
    assert_eq!(answer.items[0].number, Some(prw_types::PrNumber::new(215)));
    assert_eq!(answer.count(ActivityKind::Review), 90);
    assert_eq!(answer.models[0].facts, "1 pass");
}

#[test]
fn a_failed_answer_of_activity_says_why() {
    let serving = Answering::new(
        "activity-failed",
        "500 Internal Server Error",
        r#"{"error":"failed","message":"the logs could not be read"}"#,
    );
    let said = served(serving.state_dir.clone())
        .activity(ActivityAsk::default())
        .recv()
        .unwrap();
    serving.finish();
    assert_eq!(said, Err("the logs could not be read".to_string()));
}

#[test]
fn logs_asks_name_and_after_or_before() {
    for (which, query) in [
        (Which::Last, "name=events&t="),
        (Which::After(820), "name=events&after=820&t="),
        (Which::Before(-3), "name=events&before=-3&t="),
    ] {
        let serving = Answering::new(
            "logs",
            "200 OK",
            r#"{"name":"events","file":"events.log","path":"/state/logs/events.log","lines":[{"n":120,"at":"2026-11-23T14:41:00Z","repo":"web","number":81,"url":null,"kind":"update","text":"new PR","details":[]}],"end":820,"older":true,"total":1}"#,
        );
        let ask = LogsAsk {
            name: LogName::Events,
            which,
        };
        let answer = served(serving.state_dir.clone())
            .logs(ask)
            .recv()
            .unwrap()
            .unwrap();
        let request = serving.finish();
        assert!(
            request.starts_with(&format!("GET /api/logs?{query}")),
            "{which:?}: {request}"
        );
        assert_eq!(
            (answer.end, answer.older, answer.total),
            (820, true, Some(1))
        );
        assert_eq!(answer.lines[0].text, "new PR");
    }
}

#[test]
fn reveal_log_posts_its_name() {
    for (name, word) in [(LogName::Events, "events"), (LogName::Errors, "errors")] {
        let serving = Answering::new(
            "reveal-log",
            "200 OK",
            r#"{"ok":true,"message":"Showing the file"}"#,
        );
        let said = served(serving.state_dir.clone())
            .reveal(Reveal::Log(name))
            .recv()
            .unwrap();
        let request = serving.finish();
        assert_eq!(said, Ok("Showing the file".to_string()), "{word}");
        assert!(
            request.starts_with("POST /api/action?"),
            "{word}: {request}"
        );
        assert!(
            request.ends_with(&format!(
                r#"{{"action":"{}","name":"{word}"}}"#,
                ButtonWord::RevealLog.as_str()
            )),
            "{word}: {request}"
        );
    }
}

#[test]
fn sessions_asks_its_page() {
    let serving = Answering::new(
        "sessions",
        "200 OK",
        r#"{"rows":[{"id":"review-api-212","name":"api #212 · review","facts":"running · started 14:41","detail":"","tone":"blue","state":"running","own":"","startedAt":"2026-11-23T14:41:00Z","endedAt":null,"watchlog":[]}],"page":2,"pages":3,"total":120,"live":1,"rogue":0,"path":"/state/pr-watch.db"}"#,
    );
    let answer = served(serving.state_dir.clone())
        .sessions(2)
        .recv()
        .unwrap()
        .unwrap();
    let request = serving.finish();
    assert!(
        request.starts_with("GET /api/sessions?page=2&t="),
        "{request}"
    );
    assert_eq!((answer.page, answer.pages, answer.live), (2, 3, 1));
    assert_eq!(answer.rows[0].name, "api #212 · review");
}

#[test]
fn session_screen_asks_its_id() {
    let serving = Answering::new(
        "session-screen",
        "200 OK",
        r#"{"ok":true,"live":true,"ended":"","rows":[[{"text":"ready","fg":{"ansi":2},"bg":"ground","bold":false,"dim":false,"italic":false,"under":false}]]}"#,
    );
    let screen = served(serving.state_dir.clone())
        .session_screen("a/b c".into(), "1.20".into())
        .recv()
        .unwrap()
        .unwrap();
    let request = serving.finish();
    assert!(
        request.starts_with("GET /api/sessions/screen?id=a%2Fb%20c&since=1.20&t="),
        "{request}"
    );
    assert!(screen.live);
    assert_eq!(screen.rows[0][0].text, "ready");
}

#[test]
fn session_keys_post_the_keys_with_the_token_and_the_windows_own_origin() {
    let serving = Answering::new("session-keys", "200 OK", r#"{"ok":true}"#);
    let said = served(serving.state_dir.clone())
        .session_keys("review-api-212".into(), "ls\t\u{1b}\r".into())
        .recv()
        .unwrap();
    let request = serving.finish();
    assert!(said.is_ok(), "{said:?}");
    assert!(
        request.starts_with("POST /api/sessions/keys?t="),
        "{request}"
    );
    assert!(
        request.contains("\r\nOrigin: http://127.0.0.1:"),
        "{request}"
    );
    let sent = request.split("\r\n\r\n").nth(1).unwrap();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(sent).unwrap(),
        json!({"id": "review-api-212", "keys": "ls\t\u{1b}\r"})
    );
}

#[test]
fn a_session_with_no_screen_says_why() {
    let serving = Answering::new(
        "session-no-screen",
        "404 Not Found",
        r#"{"ok":false,"message":"No screen for this session."}"#,
    );
    let said = served(serving.state_dir.clone())
        .session_screen("nobody".into(), String::new())
        .recv()
        .unwrap();
    serving.finish();
    assert_eq!(said, Err("No screen for this session.".to_string()));
}

#[test]
fn approve_posts_its_head() {
    let (path, body) = Served::request(CardAction::Approve {
        key: "api#220".into(),
        repo: "api".into(),
        number: prw_types::PrNumber::new(220),
        head: "5baf4e2c0a1b".into(),
    });
    assert_eq!(path, "/api/approve", "the page's own Approve");
    assert_eq!(
        body,
        json!({"repo": "api", "pr": 220, "head": "5baf4e2c0a1b"}),
        "the PR and the head `prw` named, which the approval is posted at"
    );
}

#[test]
fn review_now_posts_its_press_and_reads_the_busy_question() {
    let serving = Answering::new(
        "review-now",
        "200 OK",
        r#"{"ok":true,"message":"api #212: waits at the front, its queue's workers are busy","busy":{"key":"api#212","queue":"prs","title":"All 2 PR-review workers are busy","sub":"Start api #212 now?","pause":{"repo":"web","pr":81,"title":"Pause web #81 and start it","text":"web #81 started by itself at 11:02."},"add":{"title":"Add another worker and start it","text":"3 reviews at the same time."},"wait":{"title":"Wait at the front","text":"It starts when a worker is free."}},"status":{"repos":[]}}"#,
    );
    let pressed = served(serving.state_dir.clone())
        .review_now(prw_types::PrKey::new(
            "api".parse().unwrap(),
            prw_types::PrNumber::new(212),
        ))
        .recv()
        .unwrap()
        .unwrap();
    let request = serving.finish();
    assert!(request.starts_with("POST /api/action"), "{request}");
    let sent = request.split("\r\n\r\n").nth(1).unwrap();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(sent).unwrap(),
        json!({"action": "review-now", "repo": "api", "pr": 212}),
        "the page's own Review now, on the PR the card is of"
    );
    assert_eq!(
        pressed.message,
        "api #212: waits at the front, its queue's workers are busy"
    );
    let question = pressed.busy.expect("the busy question comes with it");
    assert_eq!(question.key, "api#212");
    let ways: Vec<&str> = question.ways().iter().map(|(how, _)| *how).collect();
    assert_eq!(
        ways,
        ["pause", "add", "wait"],
        "the order the question lists them"
    );
    assert_eq!(question.kept, None);
}

#[test]
fn a_refused_review_now_says_why() {
    let serving = Answering::new(
        "review-now-refused",
        "400 Bad Request",
        r#"{"ok":false,"message":"api #212: its review runs now"}"#,
    );
    let answer = served(serving.state_dir.clone())
        .review_now(prw_types::PrKey::new(
            "api".parse().unwrap(),
            prw_types::PrNumber::new(212),
        ))
        .recv()
        .unwrap();
    serving.finish();
    assert_eq!(answer, Err("api #212: its review runs now".to_string()));
}

#[test]
fn a_refused_review_now_says_why_without_the_prs_name() {
    let serving = Answering::new(
        "review-now-line",
        "400 Bad Request",
        r#"{"ok":false,"message":"api #212: its review is paused: Resume it","line":"its review is paused: Resume it"}"#,
    );
    let answer = served(serving.state_dir.clone())
        .review_now(prw_types::PrKey::new(
            "api".parse().unwrap(),
            prw_types::PrNumber::new(212),
        ))
        .recv()
        .unwrap();
    serving.finish();
    assert_eq!(
        answer,
        Err("its review is paused: Resume it".to_string()),
        "the card of the PR says it, as the page's card does: its name is on the card already"
    );
}

#[test]
fn busy_posts_review_busy_with_how_and_always() {
    let (path, body) = Served::request(CardAction::Busy {
        key: "api#212".into(),
        repo: "api".into(),
        number: prw_types::PrNumber::new(212),
        how: "pause".into(),
        always: true,
    });
    assert_eq!(path, "/api/action", "the page's own answer to the question");
    assert_eq!(
        body,
        json!({"action": "review-busy", "repo": "api", "pr": 212, "how": "pause", "always": true})
    );
}

#[test]
fn held_mine_posts_usage_mine() {
    let (path, body) = Served::request(CardAction::HeldMine {
        key: "api#212".into(),
    });
    assert_eq!(path, "/api/usage/mine");
    assert_eq!(body, json!({"key": "api#212"}));
}

#[test]
fn stages_asks_a_tickets_map_by_its_key_and_a_prs_by_repo_and_number() {
    let body = r#"{"ok":true,"kind":"ticket","sub":"API-212","key":"API-212","line":[{"t":"3","b":true}],"picture":{"view":[0,0,100,50],"boxes":[]}}"#;
    let ticket = Answering::new("stages-ticket", "200 OK", body);
    let answer = served(ticket.state_dir.clone())
        .stages("ticket:API-212".into())
        .recv()
        .unwrap()
        .unwrap();
    let request = ticket.finish();
    assert!(
        request.starts_with("GET /api/stages?ticket=API-212&t="),
        "{request}"
    );
    assert_eq!(answer.sub, "API-212");
    assert_eq!(answer.picture.view, [0.0, 0.0, 100.0, 50.0]);

    let pr = Answering::new("stages-pr", "200 OK", body);
    served(pr.state_dir.clone())
        .stages("api#195".into())
        .recv()
        .unwrap()
        .unwrap();
    let request = pr.finish();
    assert!(
        request.starts_with("GET /api/stages?repo=api&number=195&t="),
        "{request}"
    );

    let review = Answering::new("stages-review", "200 OK", body);
    served(review.state_dir.clone())
        .stages("review:web#78".into())
        .recv()
        .unwrap()
        .unwrap();
    let request = review.finish();
    assert!(
        request.starts_with("GET /api/stages?repo=web&number=78&review=1&t="),
        "a teammate's PR you review asks for its own map: {request}"
    );
}

#[test]
fn stages_of_a_ticket_nothing_is_kept_for_says_why() {
    let serving = Answering::new(
        "stages-none",
        "404 Not Found",
        r#"{"ok":false,"message":"Nothing is kept for this PR."}"#,
    );
    let said = served(serving.state_dir.clone())
        .stages("ticket:NONE-9".into())
        .recv()
        .unwrap();
    serving.finish();
    assert_eq!(said, Err("Nothing is kept for this PR.".to_string()));
}

#[test]
fn comments_asks_the_ticket_and_keeps_a_jira_that_did_not_answer_as_a_failure() {
    let serving = Answering::new(
        "comments",
        "200 OK",
        r#"{"ok":true,"rows":[{"key":"API-212","id":"7","who":"Ana","full":"2026-10-21T10:00:00.000+0200","url":"https://jira/browse/API-212?focusedCommentId=7","body":"Thanks"}]}"#,
    );
    let all = served(serving.state_dir.clone())
        .comments("API-212".into())
        .recv()
        .unwrap()
        .unwrap();
    let request = serving.finish();
    assert!(
        request.starts_with("GET /api/tickets/comments?key=API-212&t="),
        "{request}"
    );
    assert_eq!(all.count_of("API-212"), 1);
    assert_eq!(all.rows[0].when(), "2026-10-21 10:00");

    let down = Answering::new(
        "comments-down",
        "200 OK",
        r#"{"ok":false,"message":"Can't read Jira comments: no Jira login"}"#,
    );
    let all = served(down.state_dir.clone())
        .comments("API-212".into())
        .recv()
        .unwrap()
        .unwrap();
    down.finish();
    assert_eq!(
        all.failure(),
        Some("Can't read Jira comments: no Jira login")
    );
}

#[test]
fn the_update_line_reads_api_update_line() {
    let serving = Answering::new(
        "update-line",
        "200 OK",
        r#"{"show":"line","words":"v1.261.17 available","why":"this copy has local changes","dialog":{"sub":"v1.261.16 → v1.261.17 · the newest release on x","warnings":["this copy has local changes"],"notes":[{"title":"v1.261.17 · 2026-11-23","lines":["Fixed the sweep"],"parts":[]}]}}"#,
    );
    let answer = served(serving.state_dir.clone())
        .update_line()
        .recv()
        .unwrap()
        .unwrap();
    let request = serving.finish();
    assert!(request.starts_with("GET /api/update/line"), "{request}");
    assert_eq!(answer.show, prw_window::updateline::Show::Line);
    assert_eq!(
        answer.said(),
        "v1.261.17 available \u{b7} this copy has local changes"
    );
    assert_eq!(answer.dialog.notes[0].lines, ["Fixed the sweep"]);
}

#[test]
fn update_now_posts_api_update_and_gives_its_words_or_why_not() {
    let serving = Answering::new(
        "update-now",
        "200 OK",
        r#"{"ok":true,"message":"updated v1.261.16 -> v1.261.17","updated":true}"#,
    );
    let said = served(serving.state_dir.clone())
        .update_now()
        .recv()
        .unwrap();
    let request = serving.finish();
    assert!(request.starts_with("POST /api/update?"), "{request}");
    assert_eq!(said, Ok("updated v1.261.16 -> v1.261.17".to_string()));

    let refusing = Answering::new(
        "update-refused",
        "409 Conflict",
        r#"{"ok":false,"message":"not updated: local changes to tracked files (a.rs)"}"#,
    );
    let refused = served(refusing.state_dir.clone())
        .update_now()
        .recv()
        .unwrap();
    refusing.finish();
    assert_eq!(
        refused,
        Err("not updated: local changes to tracked files (a.rs)".to_string())
    );
}

#[test]
fn settings_fields_reads_api_settings_fields_into_sections_of_settings_with_parts() {
    let serving = Answering::new(
        "settings-fields",
        "200 OK",
        r#"{"sections":{"general":[{"name":"Title","help":"The name.","advanced":false,"group":"","parts":[{"key":"title","label":"","kind":"text","value":"Our PRs","default":"PR watch","live":true,"choices":[]}]}],"checking":[{"name":"Check PRs every","help":"","advanced":false,"group":"","parts":[{"key":"check_interval","label":"","kind":"time","value":"300","default":"60","live":true,"choices":[["0","Manual"],["300","5 min"]]}]}]}}"#,
    );
    let answer = served(serving.state_dir.clone())
        .fields()
        .recv()
        .unwrap()
        .unwrap();
    let request = serving.finish();
    assert!(request.starts_with("GET /api/settings/fields"), "{request}");
    let title = &answer.section("general")[0].parts[0];
    assert_eq!(
        (
            title.key.as_str(),
            title.value.as_str(),
            title.default.as_str()
        ),
        ("title", "Our PRs", "PR watch")
    );
    assert_eq!(title.kind, prw_window::fields::FieldKind::Text);
    let check = &answer.section("checking")[0].parts[0];
    assert_eq!(check.kind, prw_window::fields::FieldKind::Time);
    assert_eq!(check.choices[1], ["300", "5 min"]);
    assert_eq!(answer.section("reviews"), []);
}

#[test]
fn the_look_is_read_from_and_kept_at_api_ui() {
    let serving = Answering::new(
        "look",
        "200 OK",
        r#"{"ui": {"mode": "dark", "darkTheme": "mocha", "lightTheme": "latte"}}"#,
    );
    let look = served(serving.state_dir.clone())
        .look()
        .recv()
        .unwrap()
        .unwrap();
    let request = serving.finish();
    assert!(request.starts_with("GET /api/ui?"), "{request}");
    assert_eq!(look.dark, "mocha");
    assert_eq!(look.light, "latte");

    let serving = Answering::new("keep-look", "200 OK", r#"{"ok":true,"ui":{}}"#);
    let said = served(serving.state_dir.clone())
        .keep_look(look)
        .recv()
        .unwrap();
    let request = serving.finish();
    assert!(said.is_ok(), "{said:?}");
    assert!(request.starts_with("POST /api/ui?"), "{request}");
    assert!(
        request.ends_with(r#"{"darkTheme":"mocha","lightTheme":"latte","mode":"dark"}"#),
        "{request}"
    );
}

#[test]
fn panel_reads_api_panel() {
    let serving = Answering::new(
        "panel",
        "200 OK",
        r##"{"configured":true,"yourTurn":2,"needsYou":1,"count":3,"look":{"badge":"off","dot":false,"grey":true},"tip":"PR Watch: shut down","line":"Watcher off","state":{"text":"Shut down","since":"21:50","tone":"red","off":true},"off":true,"manual":false,"interval":60,"presets":[{"seconds":0,"text":"manual"},{"seconds":60,"text":"1 min"}],"tiles":[{"id":"me","name":"your turn","count":2,"caption":"Your turn · 2","more":0,"rows":[{"repo":"api","number":7,"title":"Cancel an order","url":"https://github.com/acme/api/pull/7","right":{"text":"#7","tone":""}}]}],"switches":[{"id":"notify","name":"Notifications","on":true}],"errors":{"open":1,"worst":"critical"},"running":["api #7"],"update":null}"##,
    );
    let answer = served(serving.state_dir.clone())
        .panel()
        .recv()
        .unwrap()
        .unwrap();
    let request = serving.finish();
    assert!(request.starts_with("GET /api/panel"), "{request}");
    assert_eq!(
        (answer.count, answer.your_turn, answer.needs_you),
        (3, 2, 1)
    );
    assert_eq!(answer.look.badge, Some(prw_window::menuicon::Badge::Off));
    assert!(answer.look.grey && !answer.look.dot);
    assert_eq!(answer.tiles[0].rows[0].number, prw_types::PrNumber::new(7));
    assert_eq!(answer.every(), "1 min");
    assert_eq!(answer.running, ["api #7"]);
}

#[test]
fn a_panel_press_is_the_pages_own_press() {
    use prw_window::panel::PanelPress;
    let (path, body) = Served::panel_request(PanelPress::PowerOn);
    assert_eq!(path, "/api/action");
    assert_eq!(body, json!({"action": "power-on"}));

    let (_, body) = Served::panel_request(PanelPress::Shutdown { review: None });
    assert_eq!(body, json!({"action": "shutdown"}));
    let (_, body) = Served::panel_request(PanelPress::Shutdown {
        review: Some("finish".into()),
    });
    assert_eq!(body, json!({"action": "shutdown", "review": "finish"}));

    let (_, body) = Served::panel_request(PanelPress::Interval { seconds: 300 });
    assert_eq!(body, json!({"action": "interval", "seconds": 300}));

    let (_, body) = Served::panel_request(PanelPress::Switch {
        id: "auto-review".into(),
        on: true,
    });
    assert_eq!(body, json!({"action": "auto-review-on"}));
    let (_, body) = Served::panel_request(PanelPress::Switch {
        id: "notify".into(),
        on: false,
    });
    assert_eq!(body, json!({"action": "notify-off"}));

    let (path, body) = Served::panel_request(PanelPress::PauseNoteSeen);
    assert_eq!(
        (path, body),
        ("/api/action", json!({"action": "pause-note-seen"}))
    );
    let (_, body) = Served::panel_request(PanelPress::TakeWatcher);
    assert_eq!(body, json!({"action": "take-watcher"}));
}

#[test]
fn update_check_posts_api_update_check_and_gives_its_words_or_why_not() {
    let serving = Answering::new(
        "update-check",
        "200 OK",
        r#"{"ok":true,"message":"up to date","install":false,"update":{}}"#,
    );
    let said = served(serving.state_dir.clone())
        .update_check()
        .recv()
        .unwrap();
    let request = serving.finish();
    assert!(request.starts_with("POST /api/update/check?"), "{request}");
    assert_eq!(said, Ok("up to date".to_string()));

    let failing = Answering::new(
        "update-check-failed",
        "500 Internal Server Error",
        r#"{"ok":false,"message":"could not reach GitHub"}"#,
    );
    let failed = served(failing.state_dir.clone())
        .update_check()
        .recv()
        .unwrap();
    failing.finish();
    assert_eq!(failed, Err("could not reach GitHub".to_string()));
}

#[test]
fn whats_new_reads_the_notes_of_one_version() {
    let serving = Answering::new(
        "whats-new",
        "200 OK",
        r#"{"ok":true,"entries":[{"title":"v1.261.16 · 2026-11-23","lines":[],"parts":[{"title":"A fix","lines":["It works."]}]}],"more":false}"#,
    );
    let answer = served(serving.state_dir.clone())
        .whats_new("v1.261.16".into())
        .recv()
        .unwrap()
        .expect("a read answer");
    let request = serving.finish();
    assert!(
        request.starts_with("GET /api/whatsnew?at=v1.261.16"),
        "{request}"
    );
    assert!(answer.ok);
    assert_eq!(answer.entries[0].parts[0].lines, ["It works."]);
}

#[test]
fn merged_reads_the_lists_of_one_repo() {
    let serving = Answering::new(
        "merged",
        "200 OK",
        r##"{"prs":{"heading":"Merged today","count":1,"rows":[{"key":"web#75","repo":"web","number":75,"title":"Keep the cart","url":"https://github.com/acme/web/pull/75","branch":"feature/cart","meta":"#75 · sam · 14:41","by":"merged by sam","gone":false,"refused":null,"delete":{"state":"offer","label":"Delete branch","tip":"Deletes feature/cart","ask":{"title":"Delete feature/cart on GitHub?","lines":["a line"],"yes":"Delete branch"}}}],"older":[],"olderWord":null,"bulk":null},"mine":null}"##,
    );
    let answer = served(serving.state_dir.clone())
        .merged(Some("a/b".into()))
        .recv()
        .unwrap()
        .unwrap();
    let request = serving.finish();
    assert!(
        request.starts_with("GET /api/merged?repo=a%2Fb&t="),
        "{request}"
    );
    let list = answer.prs.unwrap();
    assert_eq!(list.rows[0].meta, "#75 \u{b7} sam \u{b7} 14:41");
    assert!(answer.mine.is_none());
}

#[test]
fn every_merged_press_posts_the_pages_own_body_to_its_address() {
    use prw_window::merged::{MergedPr, MergedPress};
    let pr = |number| MergedPr {
        repo: "web".into(),
        pr: prw_types::PrNumber::new(number),
    };
    let presses = [
        (
            MergedPress::Remove(pr(75)),
            "POST /api/merged/remove?t=",
            r#"{"pr":75,"repo":"web"}"#,
        ),
        (
            MergedPress::Branch(pr(75)),
            "POST /api/merged/branch?t=",
            r#"{"pr":75,"repo":"web"}"#,
        ),
        (
            MergedPress::Clear(vec![pr(75), pr(76)]),
            "POST /api/merged/clear?t=",
            r#"{"prs":[{"pr":75,"repo":"web"},{"pr":76,"repo":"web"}]}"#,
        ),
        (
            MergedPress::Branches(vec![pr(75)]),
            "POST /api/merged/branches?t=",
            r#"{"prs":[{"pr":75,"repo":"web"}]}"#,
        ),
        (
            MergedPress::Hand(pr(75), "Press Reload".into(), true),
            "POST /api/merged/hand?t=",
            r#"{"pr":75,"repo":"web","step":"Press Reload","ticked":true}"#,
        ),
    ];
    for (at, (press, line, body)) in presses.into_iter().enumerate() {
        let serving = Answering::new(
            &format!("merged-press-{at}"),
            "200 OK",
            r#"{"ok":true,"message":"Deleted feature/cart"}"#,
        );
        let said = served(serving.state_dir.clone())
            .merged_press(press)
            .recv()
            .unwrap();
        let request = serving.finish();
        assert!(request.starts_with(line), "{request}");
        assert!(request.ends_with(body), "{request}");
        assert_eq!(said, Ok("Deleted feature/cart".to_string()));
    }
}

#[test]
fn a_refused_merged_press_says_why() {
    use prw_window::merged::{MergedPr, MergedPress};
    let serving = Answering::new(
        "merged-refused",
        "502 Bad Gateway",
        r#"{"ok":false,"message":"Protected branch (HTTP 422)"}"#,
    );
    let said = served(serving.state_dir.clone())
        .merged_press(MergedPress::Branch(MergedPr {
            repo: "web".into(),
            pr: prw_types::PrNumber::new(75),
        }))
        .recv()
        .unwrap();
    serving.finish();
    assert_eq!(said, Err("Protected branch (HTTP 422)".to_string()));
}

#[test]
fn recent_asks_its_repo_and_page() {
    let serving = Answering::new(
        "recent",
        "200 OK",
        r#"{"items":[{"at":"2026-11-23T14:41:00Z","kind":"new","what":"api#3: new PR","full":null,"url":"https://github.com/acme/api/pull/3","author":{"login":"lena","name":"Lena Kim","said":false}}],"page":2,"pages":3,"total":12}"#,
    );
    let answer = served(serving.state_dir.clone())
        .recent(prw_window::recent::RecentAsk {
            repo: Some("api".into()),
            page: 2,
        })
        .recv()
        .unwrap()
        .unwrap();
    let request = serving.finish();
    assert!(
        request.starts_with("GET /api/recent?repo=api&page=2&t="),
        "{request}"
    );
    assert_eq!((answer.page, answer.pages, answer.total), (2, 3, 12));
    assert_eq!(answer.items[0].what, "api#3: new PR");
}

#[test]
fn a_tool_read_asks_its_address_and_gives_the_json_of_the_answer() {
    let serving = Answering::new(
        "tool-read",
        "200 OK",
        r#"{"host":"github.com","repos":[{"repo":"acme/api"}]}"#,
    );
    let told = served(serving.state_dir.clone())
        .tool_read("/api/settings/repos".into())
        .recv()
        .unwrap();
    let request = serving.finish();
    assert!(request.starts_with("GET /api/settings/repos"), "{request}");
    assert!(told.ok);
    assert_eq!(told.body["repos"][0]["repo"], "acme/api");
}

#[test]
fn a_tool_post_sends_its_body_and_a_refusal_keeps_its_json_with_the_view_after() {
    let serving = Answering::new(
        "tool-post",
        "400 Bad Request",
        r#"{"ok":false,"message":"short name must be unique","errors":{"repos.web":"short name must be unique"},"view":{"repos":[]}}"#,
    );
    let told = served(serving.state_dir.clone())
        .tool_post(
            "/api/settings/repos".into(),
            json!({"do": "repo.set", "repo": "acme/api", "key": "name", "value": "web"}),
        )
        .recv()
        .unwrap();
    let request = serving.finish();
    assert!(request.starts_with("POST /api/settings/repos"), "{request}");
    assert!(request.contains(r#""do":"repo.set""#), "{request}");
    assert!(!told.ok);
    assert_eq!(told.message(), "short name must be unique");
    assert_eq!(
        told.body["errors"]["repos.web"],
        "short name must be unique"
    );
    assert!(told.body["view"]["repos"].is_array());
}

#[test]
fn a_tool_answer_that_is_not_json_says_why_in_its_message() {
    let serving = Answering::new("tool-text", "502 Bad Gateway", "not json");
    let told = served(serving.state_dir.clone())
        .tool_read("/api/settings/ai-provider".into())
        .recv()
        .unwrap();
    serving.finish();
    assert!(!told.ok);
    assert_eq!(told.message(), "prw serve answered HTTP 502");
}

#[test]
fn settings_fields_found_asks_with_the_words_encoded_and_with_none_asks_for_all() {
    let serving = Answering::new("settings-find", "200 OK", r#"{"sections":{}}"#);
    let answer = served(serving.state_dir.clone())
        .fields_found("merge squash & more".into())
        .recv()
        .unwrap()
        .unwrap();
    let request = serving.finish();
    assert!(
        request.starts_with("GET /api/settings/fields?find=merge%20squash%20%26%20more"),
        "{request}"
    );
    assert_eq!(answer.section("general"), []);
    let serving = Answering::new("settings-find-none", "200 OK", r#"{"sections":{}}"#);
    served(serving.state_dir.clone())
        .fields_found("  ".into())
        .recv()
        .unwrap()
        .unwrap();
    let request = serving.finish();
    assert!(
        request.starts_with("GET /api/settings/fields?t=tok"),
        "no search in it: {request}"
    );
}

fn raw(words: &[&str]) -> Vec<String> {
    words.iter().map(std::string::ToString::to_string).collect()
}

#[test]
fn the_apps_own_program_starts_the_window_as_the_app() {
    let program = Some(std::ffi::OsStr::new(
        "/Applications/PR Watch.app/Contents/MacOS/PR Watch",
    ));
    assert_eq!(
        WindowWords::as_the_app(program, raw(&[])),
        raw(&["window", "--app"])
    );
    assert_eq!(
        WindowWords::as_the_app(program, raw(&["-psn_0_123", "--relaunched", "hidden"])),
        raw(&["window", "--app", "--relaunched", "hidden"])
    );
}

#[test]
fn the_apps_own_program_still_runs_a_word_it_is_given_and_prw_is_left_as_it_is() {
    let program = Some(std::ffi::OsStr::new(
        "/x/PR Watch.app/Contents/MacOS/PR Watch",
    ));
    let notify = raw(&["window", "notify", "{}"]);
    assert_eq!(WindowWords::as_the_app(program, notify.clone()), notify);
    let prw = Some(std::ffi::OsStr::new("/usr/local/bin/prw"));
    assert_eq!(WindowWords::as_the_app(prw, raw(&[])), raw(&[]));
    assert_eq!(
        WindowWords::as_the_app(prw, raw(&["window"])),
        raw(&["window"])
    );
}

#[test]
fn draw_lag_writes_the_actions_log_and_warns_errors_only_over_two_seconds() {
    let folder = std::env::temp_dir().join(format!("prw-window-lag-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let state_dir = StateDir::new(folder.clone());
    Served::record_draw_lag(&state_dir, "auth#276", "reviewing", 2);
    let conn = prw_store::store::open(&state_dir.db()).unwrap();
    let count: i64 = conn
        .rx()
        .query_row(
            "SELECT COUNT(*) FROM errors WHERE source = 'draw lag'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(count, 0);

    Served::record_draw_lag(&state_dir, "auth#276", "ended", 3);
    let logged = std::fs::read_to_string(state_dir.log(prw_core::log::ACTIONS)).unwrap();
    assert!(
        logged.contains("draw lag: auth#276 reviewing 2 s"),
        "{logged}"
    );
    assert!(logged.contains("draw lag: auth#276 ended 3 s"), "{logged}");
    let (severity, message): (String, String) = conn
        .rx()
        .query_row(
            "SELECT severity, message FROM errors WHERE source = 'draw lag'",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!(severity, "warning");
    assert_eq!(message, "The window showed auth#276 ended 3 s late");
    drop(conn);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn draw_lag_writes_one_spans_line() {
    let folder = std::env::temp_dir().join(format!("prw-window-lag-span-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let state_dir = StateDir::new(folder.clone());
    let ((), lines) = prw_core::spans::Spans::caught(&state_dir, || {
        Served::record_draw_lag(&state_dir, "auth#276", "reviewing", 1);
    });
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0]["span"], "window.lag");
    assert_eq!(lines[0]["ms"], 1000);
    assert_eq!(lines[0]["key"], "auth#276");
    assert_eq!(lines[0]["state"], "reviewing");
    let _ = std::fs::remove_dir_all(&folder);
}
