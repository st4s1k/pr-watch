//! The controls of the page that `prw serve` still answers (the switch, parts 1 and 7): the controls list
//! (`dev/specs/controls-list.md`) has `prw serve` answering each backticked request under Cards. The controls the switch
//! built (`hours`, `thread-autopush`, `conflict-solve` and the two words that went with the LaunchAgent) work. `prw` runs
//! as a program in the testkit's sandbox; the test reads the list as a file. The window's own test of the list is
//! `crates/window/tests/controls.rs`.
use crate::common;
use crate::common::session_id;
use prw_core::session::Kind;

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use common::ghworld::{answer, mine, open_prs, open_prs_with};
use common::gitworld::{remote, BRANCH};
use common::server::Server;
use common::{World, PRW};
use serde_json::{json, Value};
use testkit::Sandbox;

/// What prw serve says for an address it does not have (`routes::not_yet`).
const NOT_YET: &str = "not built into this prw yet";

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The list file, its text.
fn list() -> String {
    fs::read_to_string(repo().join("dev/specs/controls-list.md"))
        .expect("dev/specs/controls-list.md")
}

/// The text of one `## <name>` section of the list.
fn section(text: &str, name: &str) -> String {
    let from = text
        .find(&format!("\n## {name}"))
        .unwrap_or_else(|| panic!("the list has no section {name}"));
    let rest = &text[from + 1..];
    let end = rest[3..].find("\n## ").map_or(rest.len(), |at| at + 3);
    rest[..end].to_string()
}

/// What the lines of a section send: the backticked `GET /api/x`, `POST /api/x` and `POST /api/action word`.
fn tokens(text: &str) -> (BTreeSet<String>, BTreeSet<String>) {
    let (mut addresses, mut words) = (BTreeSet::new(), BTreeSet::new());
    for part in text.split('`').skip(1).step_by(2) {
        let Some((method, rest)) = part.split_once(' ') else {
            continue;
        };
        if !["GET", "POST"].contains(&method) || !rest.starts_with("/api/") {
            continue;
        }
        match rest.strip_prefix("/api/action ") {
            Some(word) => words.insert(word.trim().to_string()),
            None => addresses.insert(rest.trim().to_string()),
        };
    }
    (addresses, words)
}

fn started() -> (Sandbox, Server) {
    let s = Sandbox::new(PRW);
    s.config(
    r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}], "check_interval": 0}"#,
);
    let server = Server::start(&s, &[]);
    (s, server)
}

#[test]
fn prw_serve_answers_every_listed_control() {
    let text = list();
    let (addresses, words) = tokens(&section(&text, "Cards"));
    let (_s, server) = started();
    let not_built =
        |reply: &common::server::Reply| reply.code == 404 && reply.body.contains(NOT_YET);
    let mut lacking = Vec::new();
    for address in &addresses {
        // an address that takes a POST answers a GET with 405: it is there; one it lacks answers 404 with its line
        let reply = server.api("GET", address, &json!({}));
        if not_built(&reply) {
            lacking.push(address.clone());
        }
    }
    for word in words
        .iter()
        .filter(|word| !["shutdown", "power-on"].contains(&word.as_str()))
    {
        let reply = server.api("POST", "/api/action", &json!({"action": word}));
        if not_built(&reply) {
            lacking.push(format!("action {word}"));
        }
    }
    assert!(lacking.is_empty(), "prw serve lacks: {lacking:#?}");
}

const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}],
"solve_conflicts": {"on": false}, "check_interval": 0}"#;

#[test]
fn the_controls_built_for_the_switch_work() {
    let w = World::new(CONFIG);
    let remote = remote(&w.s);
    remote.main_moves(&w.s, "b.txt", "main's version\n");
    open_prs(
        &w.s,
        &[mine(167, (&remote.head, BRANCH, "main"), "conflict")],
    );
    for _ in 0..2 {
        let run = w.s.prw(&["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
    }
    let server = Server::start(&w.s, &[]);
    let press = |body: Value| server.api("POST", "/api/action", &body);
    let config = || -> Value {
        serde_json::from_str(&fs::read_to_string(w.s.state().join("config.json")).unwrap()).unwrap()
    };
    let card = || server.api("GET", "/api/status", &json!({})).json()["myPrs"][0].clone();

    // Working hours: the times and the switch, a wrong time refused with nothing saved
    let set = press(json!({"action": "hours", "from": "09:00", "to": "17:30", "on": true}));
    assert_eq!(set.code, 200, "{}", set.body);
    assert_eq!(
        config()["working_hours"],
        json!({"on": true, "from": "09:00", "to": "17:30"})
    );
    let off = press(json!({"action": "hours", "from": "09:00", "to": "17:30", "on": false}));
    assert_eq!(off.code, 200, "{}", off.body);
    assert_eq!(config()["working_hours"]["on"], false);
    assert_eq!(config()["working_hours"]["from"], "09:00", "the times stay");
    let wrong = press(json!({"action": "hours", "from": "9 o'clock", "to": "17:30"}));
    assert_eq!(wrong.code, 400, "{}", wrong.body);
    assert_eq!(config()["working_hours"]["from"], "09:00", "nothing saved");

    // Auto-push: the card's own switch, which needs the card's Auto-fix
    let fix_on =
        press(json!({"action": "thread-autofix", "repo": "orders", "pr": 167, "on": true}));
    assert_eq!(fix_on.code, 200, "{}", fix_on.body);
    let pushed =
        press(json!({"action": "thread-autopush", "repo": "orders", "pr": 167, "on": false}));
    assert_eq!(pushed.code, 200, "{}", pushed.body);
    assert_eq!(card()["fixPush"]["on"], false);
    let fix_off =
        press(json!({"action": "thread-autofix", "repo": "orders", "pr": 167, "on": false}));
    assert_eq!(fix_off.code, 200, "{}", fix_off.body);
    let refused =
        press(json!({"action": "thread-autopush", "repo": "orders", "pr": 167, "on": true}));
    assert_eq!(refused.json()["ok"], false, "{}", refused.body);
    assert_eq!(card()["fixPush"]["on"], false, "refused: it stays off");
    let nobody =
        press(json!({"action": "thread-autopush", "repo": "orders", "pr": 999, "on": true}));
    assert_eq!(nobody.json()["ok"], false);

    // Solve on a conflict's row: the conflict session starts, once, though the global switch is off
    assert!(w
        .session(session_id(Kind::Conflict, "ORD-5", "orders", "167"))
        .is_none());
    let solve = press(json!({"action": "conflict-solve", "repo": "orders", "pr": 167}));
    assert_eq!(solve.code, 200, "{}", solve.body);
    let session = w
        .session(session_id(Kind::Conflict, "ORD-5", "orders", "167"))
        .expect("the conflict session");
    assert_eq!(session["pr"], "orders#167");
    let again = press(json!({"action": "conflict-solve", "repo": "orders", "pr": 167}));
    assert_eq!(again.code, 200, "{}", again.body);
    assert_eq!(w.sessions().len(), 1, "one conflict session, not two");
    let none = press(json!({"action": "conflict-solve", "repo": "orders", "pr": 999}));
    assert_eq!(none.json()["ok"], false);

    // A copy of the watcher elsewhere and the note of an older pause have no meaning in prw: answered, nothing to do
    for word in ["take-watcher", "pause-note-seen"] {
        let said = press(json!({"action": word}));
        assert_eq!(said.code, 200, "{word}: {}", said.body);
        assert_eq!(said.json()["ok"], true);
    }
}

#[test]
fn the_word_presses_solve_as_the_button_does() {
    let w = World::new(CONFIG);
    let remote = remote(&w.s);
    remote.main_moves(&w.s, "b.txt", "main's version\n");
    open_prs(
        &w.s,
        &[mine(167, (&remote.head, BRANCH, "main"), "conflict")],
    );
    for _ in 0..2 {
        let run = w.s.prw(&["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
    }
    let id = session_id(Kind::Conflict, "ORD-5", "orders", "167");
    assert!(w.session(id).is_none());
    let solve = w.s.prw(&["press", "conflict-solve", "orders", "167"]);
    assert_eq!(solve.code, 0, "{}", solve.err);
    assert!(solve.out.contains("orders #167"), "{}", solve.out);
    assert_eq!(
        w.session(id).expect("the conflict session")["pr"],
        "orders#167"
    );
    let again = w.s.prw(&["press", "conflict-solve", "orders", "167"]);
    assert_eq!(again.code, 0, "{}", again.err);
    assert_eq!(w.sessions().len(), 1, "one conflict session, not two");
    let none = w.s.prw(&["press", "conflict-solve", "orders", "999"]);
    assert_eq!(none.code, 1, "{}", none.out);
    assert!(none.err.contains("orders #999"), "{}", none.err);
}

#[test]
fn the_word_refuses_as_send_does() {
    let (s, server) = started();
    let button = server
        .api(
            "POST",
            "/api/action",
            &json!({"action": "thread-send", "repo": "orders", "pr": 999}),
        )
        .json();
    assert_eq!(button["ok"], false, "{button}");
    let word = s.prw(&["press", "thread-send", "orders", "999"]);
    assert_eq!(word.code, 1, "{}", word.out);
    assert_eq!(
        word.err.trim(),
        format!("prw: {}", button["message"].as_str().unwrap())
    );
    let all = s.prw(&["press"]);
    assert_eq!(all.code, 2);
    assert!(all.err.contains("prw press rebase-now"), "{}", all.err);
}

#[test]
fn a_failing_check_is_a_row_and_its_rerun_runs_the_failed_jobs_once() {
    let w = World::new(CONFIG);
    let remote = remote(&w.s);
    let (number, mut node) = mine(167, (&remote.head, BRANCH, "main"), "clean");
    let run = "https://github.com/acme/orders/actions/runs/777/job/9";
    node["commits"] = json!({"nodes": [{"commit": {"statusCheckRollup": {"contexts": {"nodes": [
    {"__typename": "CheckRun", "name": "build", "detailsUrl": run, "completedAt": "2026-10-31T08:00:00Z",
     "status": "COMPLETED", "conclusion": "FAILURE", "isRequired": true},
    {"__typename": "StatusContext", "context": "ci/legacy", "targetUrl": "https://ci.example/1",
     "state": "FAILURE", "isRequired": true}]}}}}]});
    open_prs_with(
        &w.s,
        &[(number, node)],
        vec![answer(&["run", "rerun"], &[], String::new())],
    );
    assert_eq!(w.s.prw(&["check", "--once"]).code, 0);
    let server = Server::start(&w.s, &[]);
    let rows =
        server.api("GET", "/api/status", &json!({})).json()["myPrs"][0]["ci"]["failing"].clone();
    assert_eq!(rows.as_array().map(Vec::len), Some(2), "{rows}");
    assert_eq!(rows[0]["name"], "build");
    assert_eq!(rows[0]["url"], run);
    assert_eq!(rows[0]["run"], "777", "an Actions run has a Re-run");
    assert_eq!(rows[0]["required"], true);
    assert_eq!(rows[1]["name"], "ci/legacy");
    assert_eq!(
        rows[1]["run"],
        Value::Null,
        "a status from elsewhere has none"
    );

    let reruns = |w: &World| {
        w.s.gh_calls()
            .iter()
            .filter(|call| {
                call.iter().any(|arg| arg == "rerun") && call.iter().any(|arg| arg == "777")
            })
            .count()
    };
    let before = reruns(&w);
    let press = |check: &str| {
        server.api(
            "POST",
            "/api/action",
            &json!({"action": "check-rerun", "repo": "orders", "pr": 167, "check": check}),
        )
    };
    let done = press("build");
    assert_eq!(done.code, 200, "{}", done.body);
    assert_eq!(reruns(&w), before + 1, "{:?}", w.s.gh_calls());
    for other in ["ci/legacy", "nope", ""] {
        let said = press(other);
        assert_eq!(said.code, 400, "{other}: {}", said.body);
        assert_eq!(said.json()["ok"], false);
    }
    assert_eq!(reruns(&w), before + 1, "a refusal runs nothing");
}

mod controls_own {
    //! The controls the list (`dev/specs/controls-list.md`) once covered only by the check that `prw serve` answers them
    //! (the switch, part 7): Wait for someone, the Jira comments of a story, Stop and End chat session, take a link off a
    //! new ticket, the rules' check, the Logs folder. `prw` runs as a program in the
    //! sandbox; each press is made as the page makes it and read back from the page's own addresses. They cover what
    //! the code already did, so none of them could fail first.
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use std::fs;

    use common::chatworld::{chat, get, jira_with_create, open_started, serve_at, story};
    use common::ghworld::{mine, open_prs};
    use common::gitworld::{remote, BRANCH};
    use common::server::Server;
    use common::ticketworld::{check, post, say, setup, ticket, world_of, T0};
    use common::{wait, World, PRW};
    use serde_json::{json, Value};
    use testkit::Sandbox;

    const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}],
    "check_interval": 0, "auto_merge": {"on": true}}"#;

    #[test]
    fn wait_for_someone_holds_the_pr_and_says_who() {
        let w = World::new(CONFIG);
        let remote = remote(&w.s);
        open_prs(&w.s, &[mine(167, (&remote.head, BRANCH, "main"), "clean")]);
        assert_eq!(w.s.prw(&["check", "--once"]).code, 0);
        let server = Server::start(&w.s, &[]);
        let set = |body: Value| server.api("POST", "/api/waits/set", &body);

        let held = set(
            json!({"repo": "orders", "pr": 167, "who": "Lena", "what": "which markets count as void?", "story": true}),
        );
        assert_eq!(held.code, 200, "{}", held.body);
        assert_eq!(held.json()["ok"], true);
        let card = w.s.prw(&["cards", "--json"]).json();
        assert_eq!(card["cards"][0]["wait"]["mark"]["who"], "Lena");
        assert_eq!(card["cards"][0]["merge"]["text"], "held: waits for Lena");

        // nobody named, or no PR: refused, the mark stays
        for bad in [
            json!({"repo": "orders", "pr": 167}),
            json!({"repo": "orders", "who": "Lena"}),
        ] {
            let refused = set(bad);
            assert_eq!(refused.code, 400, "{}", refused.body);
            assert_eq!(refused.json()["ok"], false);
        }
        let card = w.s.prw(&["cards", "--json"]).json();
        assert_eq!(card["cards"][0]["wait"]["mark"]["who"], "Lena");
    }

    #[test]
    fn a_stories_comments_are_listed_oldest_first_with_their_link() {
        let mut routes = common::jiraworld::base(&[ticket("PRJ-1", "Add the thing")]);
        routes.push((
        "GET /rest/api/3/issue/PRJ-1/comment?startAt=0&maxResults=100&orderBy=-created".into(),
        json!({"total": 2, "comments": [
            {"id": "8", "created": "2026-10-28T10:00:00.000+0000", "author": {"displayName": "Lena"}, "body": "second"},
            {"id": "7", "created": "2026-10-28T09:00:00.000+0000", "author": {"displayName": "Bo"}, "body": "first"}]})
        .to_string(),
    ));
        for _ in 0..common::ticketworld::CHECKS {
            routes.extend([
                (
                    common::jiraworld::SEARCH.into(),
                    common::jiraworld::page(&[ticket("PRJ-1", "Add the thing")]),
                ),
                (
                    common::jiraworld::SEARCH.into(),
                    common::jiraworld::page(&[]),
                ),
            ]);
        }
        let jira = common::jiraworld::start(&routes);
        let w = world_of(&jira, &[("acme/orders", "orders")]);
        let _remote = remote(&w.s);
        check(&w, T0);
        let server = Server::start(&w.s, &[]);

        let listed = get(&server, "/api/tickets/comments?key=PRJ-1");
        assert_eq!(listed["ok"], true, "{listed}");
        let rows = listed["rows"].as_array().unwrap();
        assert_eq!(rows.len(), 2, "{listed}");
        assert_eq!(
            (rows[0]["who"].as_str(), rows[0]["id"].as_str()),
            (Some("Bo"), Some("7"))
        );
        assert_eq!(rows[1]["who"], "Lena");
        assert!(
            rows[0]["url"]
                .as_str()
                .unwrap()
                .ends_with("/browse/PRJ-1?focusedCommentId=7"),
            "{listed}"
        );
        let bad = server.api("GET", "/api/tickets/comments?key=nope", &json!({}));
        assert_eq!(bad.code, 400, "{}", bad.body);
    }

    #[test]
    fn stop_ends_a_chats_session_and_end_chat_session_ends_the_chat_with_its_thread_kept() {
        let (w, _jira) = setup(&[ticket("PRJ-2121", "Add the void flag to orders")]);
        let server = serve_at(&w, "chat", T0);
        let id = open_started(&server, "Chat", json!({"about": "a retry flag"}));
        let session = session_id(Kind::Chat, &id, "", "");
        assert!(wait(|| w.session(session).is_some()), "its own session");

        let stopped = post(&server, "/api/chat/stop", &json!({"id": id}));
        assert_eq!(stopped["ok"], true, "{stopped}");
        assert_eq!(stopped["chat"]["state"], "stopped");
        assert_eq!(w.state_of(session), "ended");
        let kept = chat(&server, &id);
        assert!(
            kept["messages"]
                .as_array()
                .unwrap()
                .iter()
                .any(|one| one["text"]
                    .as_str()
                    .is_some_and(|text| text.starts_with("Its session stopped"))),
            "{kept}"
        );

        let closed = post(&server, "/api/chat/close", &json!({"id": id}));
        assert_eq!(closed["ok"], true, "{closed}");
        assert_eq!(closed["chat"]["state"], "ended");
        assert!(!chat(&server, &id)["messages"]
            .as_array()
            .unwrap()
            .is_empty());
        let again = post(&server, "/api/chat/close", &json!({"id": id}));
        assert_eq!(again["ok"], true, "closing twice is fine");

        let nobody = server.api("POST", "/api/chat/stop", &json!({"id": "ffffffff"}));
        assert_eq!(nobody.json()["ok"], false, "{}", nobody.body);
        server.stop();
    }

    #[test]
    fn a_link_on_the_new_ticket_can_be_taken_off() {
        let mine = [story("PRJ-2121", "Add the void flag to orders")];
        let jira = jira_with_create(&mine);
        let w = world_of(&jira, &[("acme/orders", "orders")]);
        let _remote = remote(&w.s);
        check(&w, T0);
        let server = serve_at(&w, "nt", T0);
        let id = open_started(&server, "Chat", json!({"about": "retry"}));
        let session = session_id(Kind::Chat, &id, "", "");
        let linked = say(
            &w,
            (session, "nt"),
            &["ticket-draft", &id, "set", "link=blocks PRJ-2121"],
        );
        assert_eq!(linked.code, 0, "{}{}", linked.out, linked.err);
        let links = |server: &Server| {
            get(server, &format!("/api/newticket/draft?chat={id}"))["links"].clone()
        };
        assert_eq!(
            links(&server).as_array().map(Vec::len),
            Some(1),
            "{}",
            links(&server)
        );

        let off = post(
            &server,
            "/api/newticket/unlink",
            &json!({"chat": id, "key": "PRJ-2121"}),
        );
        assert_eq!(off["ok"], true, "{off}");
        assert_eq!(links(&server), json!([]));
        let gone = server.api(
            "POST",
            "/api/newticket/unlink",
            &json!({"chat": id, "key": "PRJ-2121"}),
        );
        assert_eq!(
            gone.json()["ok"],
            false,
            "a link that is not there: {}",
            gone.body
        );
        let odd = server.api(
            "POST",
            "/api/newticket/unlink",
            &json!({"chat": id, "key": "not a key"}),
        );
        assert_eq!(odd.json()["ok"], false, "{}", odd.body);
        server.stop();
    }

    #[test]
    fn the_rules_check_reads_the_form_and_names_a_wrong_rule() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        let server = Server::start(&s, &[]);
        let repos = json!([{"repo": "acme/orders", "name": "orders"}]);

        let fine = server.api(
        "POST",
        "/api/rules/check",
        &json!({"config": {"repos": repos, "rules": [{"repo": "orders", "review_level": "none"}]}}),
    );
        assert_eq!(fine.code, 200, "{}", fine.body);
        assert_eq!(fine.json()["ok"], true);
        assert_eq!(fine.json()["problem"], Value::Null, "{}", fine.body);

        let wrong = server.api(
        "POST",
        "/api/rules/check",
        &json!({"config": {"repos": repos, "rules": [{"repo": "orders", "review_level": "sometimes"}]}}),
    );
        assert_eq!(wrong.code, 200, "{}", wrong.body);
        let problem = &wrong.json()["problem"];
        assert!(
            problem["field"].is_string() && problem["text"].is_string(),
            "{}",
            wrong.body
        );

        let nothing = server.api("POST", "/api/rules/check", &json!({}));
        assert_eq!(nothing.code, 400, "{}", nothing.body);
    }

    #[test]
    fn the_logs_folder_opens_through_the_systems_opener() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        let log = s.home().join("opened.log");
        let server = Server::start(&s, &[("PRW_OPEN_LOG", log.to_str().unwrap())]);
        let said = post(&server, "/api/action", &json!({"action": "reveal-logs"}));
        assert_eq!(said["ok"], true, "{said}");
        let text = fs::read_to_string(&log).expect("the opener was asked");
        let opened: Value = serde_json::from_str(text.lines().next().unwrap()).unwrap();
        assert_eq!(opened["what"], "open");
        assert_eq!(opened["path"], s.state().join("logs").to_str().unwrap());
        server.stop();
    }
}
