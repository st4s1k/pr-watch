use crate::common;
use crate::common::session_id;
use prw_answers::actions::SwitchKind;
use prw_core::session::Kind;

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use common::ghworld::{mine, open_prs, open_prs_with};
use common::gitworld::{remote, BRANCH};
use common::server::Server;
use common::{World, PRW};
use serde_json::{json, Value};
use testkit::Sandbox;

const NOT_YET: &str = "not built into this app yet";

fn switch_word(word: &str) -> Option<(SwitchKind, bool, bool)> {
    let (rest, is_repo) = match word.strip_prefix("repo-") {
        Some(rest) => (rest, true),
        None => (word, false),
    };
    let (id, way) = rest.rsplit_once('-')?;
    let on = match way {
        "on" => true,
        "off" => false,
        _ => return None,
    };
    Some((SwitchKind::parse_id(id)?, on, is_repo))
}

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn list() -> String {
    fs::read_to_string(repo().join("dev/specs/controls-list.md"))
        .expect("dev/specs/controls-list.md")
}

fn section(text: &str, name: &str) -> String {
    let from = text
        .find(&format!("\n## {name}"))
        .unwrap_or_else(|| panic!("the list has no section {name}"));
    let rest = &text[from + 1..];
    let end = rest[3..].find("\n## ").map_or(rest.len(), |at| at + 3);
    rest[..end].to_string()
}

fn tokens(text: &str) -> (BTreeSet<String>, BTreeSet<String>, BTreeSet<String>) {
    let (mut gets, mut posts, mut words) = (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
    for part in text.split('`').skip(1).step_by(2) {
        let Some((method, rest)) = part.split_once(' ') else {
            continue;
        };
        if !["GET", "POST"].contains(&method) || !rest.starts_with("/api/") {
            continue;
        }
        if let Some(word) = rest.strip_prefix("/api/action ") {
            words.insert(word.trim().to_string());
        } else {
            let path = rest
                .split_whitespace()
                .next()
                .unwrap_or(rest)
                .trim()
                .to_string();
            if method == "GET" {
                gets.insert(path);
            } else {
                posts.insert(path);
            }
        }
    }
    (gets, posts, words)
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
    const TYPED_POSTS: &[&str] = &[
        "/api/activity/learned/promote",
        "/api/activity/learned/undo",
        "/api/approve",
        "/api/chat/clear",
        "/api/chat/close",
        "/api/chat/model",
        "/api/chat/open",
        "/api/chat/seen",
        "/api/chat/send",
        "/api/chat/stop",
        "/api/chat/undo",
        "/api/chat/widget",
        "/api/chat/widget/close",
        "/api/errors/acknowledge",
        "/api/merged/branch",
        "/api/merged/branches",
        "/api/merged/clear",
        "/api/merged/hand",
        "/api/merged/remove",
        "/api/newticket/create",
        "/api/newticket/discard",
        "/api/newticket/needed/dismiss",
        "/api/newticket/needed/open",
        "/api/newticket/unlink",
        "/api/newticket/update",
        "/api/sessions/keys",
        "/api/sessions/size",
        "/api/settings/repos",
        "/api/settings/set",
        "/api/settings/sign-in",
        "/api/teamcomments/mark",
        "/api/teamcomments/post",
        "/api/terminal/export",
        "/api/tickets/answer",
        "/api/tickets/auto",
        "/api/tickets/build",
        "/api/tickets/choose",
        "/api/tickets/jiramove",
        "/api/tickets/mark",
        "/api/tickets/question-dismiss",
        "/api/tickets/read",
        "/api/tickets/start",
        "/api/tickets/steps",
        "/api/tickets/stop",
        "/api/tickets/unclaim",
        "/api/ui",
        "/api/update",
        "/api/update/check",
        "/api/update/plus",
        "/api/usage/mine",
        "/api/waits/after/clear",
        "/api/waits/clear",
        "/api/waits/met",
        "/api/waits/set",
    ];
    let text = list();
    let (gets, posts, words) = tokens(&section(&text, "Cards"));
    let (_s, server) = started();
    let not_built =
        |reply: &common::server::Reply| reply.code == 404 && reply.body.contains(NOT_YET);
    let mut lacking = Vec::new();
    for address in &gets {
        let reply = server.get(address);
        if not_built(&reply) {
            lacking.push(address.clone());
        }
    }
    for address in &posts {
        if !TYPED_POSTS.contains(&address.as_str()) {
            lacking.push(address.clone());
        }
    }
    for word in words
        .iter()
        .filter(|word| !["shutdown", "power-on"].contains(&word.as_str()))
    {
        if prw_action::action::ButtonWord::parse(word).is_none() {
            match switch_word(word) {
                Some((kind, on, is_repo)) => {
                    let reply = server.press_switch(&prw_answers::actions::SwitchPress {
                        kind,
                        on,
                        repo: is_repo.then(String::new),
                        from_panel: false,
                    });
                    if not_built(&reply) {
                        lacking.push(format!("action {word}"));
                    }
                }
                None => lacking.push(format!("action {word}")),
            }
        }
    }
    assert!(lacking.is_empty(), "the app lacks: {lacking:#?}");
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
    let config = || -> Value {
        serde_json::from_str(&fs::read_to_string(w.s.state().join("config.json")).unwrap()).unwrap()
    };
    let card = || server.api("GET", "/api/status", &json!({})).json()["myPrs"][0].clone();

    let hours = |from: &str, to: &str, on: Option<bool>| {
        server.press_button(prw_action::action::Button::Settings(
            prw_action::action::SettingsButton::Hours { from, to, on },
        ))
    };
    let set = hours("09:00", "17:30", Some(true));
    assert_eq!(set.code, 200, "{}", set.body);
    assert_eq!(
        config()["working_hours"],
        json!({"on": true, "from": "09:00", "to": "17:30"})
    );
    let off = hours("09:00", "17:30", Some(false));
    assert_eq!(off.code, 200, "{}", off.body);
    assert_eq!(config()["working_hours"]["on"], false);
    assert_eq!(config()["working_hours"]["from"], "09:00", "the times stay");
    let wrong = hours("9 o'clock", "17:30", None);
    assert_eq!(wrong.code, 400, "{}", wrong.body);
    assert_eq!(config()["working_hours"]["from"], "09:00", "nothing saved");

    let autofix = |pr: u64, on: bool| {
        server.press_button(prw_action::action::Button::Fix(
            prw_action::action::FixButton::AutoFix {
                pr: Server::pr("orders", pr),
                on,
            },
        ))
    };
    let autopush = |pr: u64, on: bool| {
        server.press_button(prw_action::action::Button::Fix(
            prw_action::action::FixButton::AutoPush {
                pr: Server::pr("orders", pr),
                on,
            },
        ))
    };
    let fix_on = autofix(167, true);
    assert_eq!(fix_on.code, 200, "{}", fix_on.body);
    let pushed = autopush(167, false);
    assert_eq!(pushed.code, 200, "{}", pushed.body);
    assert_eq!(card()["fixPush"]["on"], false);
    let fix_off = autofix(167, false);
    assert_eq!(fix_off.code, 200, "{}", fix_off.body);
    let refused = autopush(167, true);
    assert_eq!(refused.json()["ok"], false, "{}", refused.body);
    assert_eq!(card()["fixPush"]["on"], false, "refused: it stays off");
    let nobody = autopush(999, true);
    assert_eq!(nobody.json()["ok"], false);

    assert!(w
        .session(session_id(Kind::Conflict, "ORD-5", "orders", "167"))
        .is_none());
    let solve_pr = |pr: u64| {
        server.press_button(prw_action::action::Button::ConflictSolve(Server::pr(
            "orders", pr,
        )))
    };
    let solve = solve_pr(167);
    assert_eq!(solve.code, 200, "{}", solve.body);
    let session = w
        .session(session_id(Kind::Conflict, "ORD-5", "orders", "167"))
        .expect("the conflict session");
    assert_eq!(session["pr"], "orders#167");
    let again = solve_pr(167);
    assert_eq!(again.code, 200, "{}", again.body);
    assert_eq!(w.sessions().len(), 1, "one conflict session, not two");
    let none = solve_pr(999);
    assert_eq!(none.json()["ok"], false);

    for button in [
        prw_action::action::Button::TakeWatcher,
        prw_action::action::Button::PauseNoteSeen,
    ] {
        let said = server.press_button_async(button);
        assert_eq!(said.code, 200, "{}", said.body);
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
        .press_button(prw_action::action::Button::Fix(
            prw_action::action::FixButton::Send {
                pr: Server::pr("orders", 999),
                ids: vec![],
            },
        ))
        .json();
    assert_eq!(button["ok"], false, "{button}");
    let word = s.prw(&["press", "thread-send", "orders", "999"]);
    assert_eq!(word.code, 1, "{}", word.out);
    assert_eq!(
        word.err.trim(),
        format!("ticket-workflow: {}", button["message"].as_str().unwrap())
    );
    let all = s.prw(&["press"]);
    assert_eq!(all.code, 2);
    assert!(
        all.err.contains("ticket-workflow press rebase-now"),
        "{}",
        all.err
    );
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
        vec![
            json!({"call": "POST repos/acme/orders/actions/runs/777/rerun-failed-jobs", "body": ""}),
        ],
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
        w.s.github_seen()
            .iter()
            .filter(|call| *call == "POST repos/acme/orders/actions/runs/777/rerun-failed-jobs")
            .count()
    };
    let before = reruns(&w);
    let press = |check: &str| {
        server.press_button(prw_action::action::Button::CheckRerun {
            pr: Server::pr("orders", 167),
            check,
        })
    };
    let done = press("build");
    assert_eq!(done.code, 200, "{}", done.body);
    assert_eq!(reruns(&w), before + 1, "{:?}", w.s.github_seen());
    for other in ["ci/legacy", "nope", ""] {
        let said = press(other);
        assert_eq!(said.code, 400, "{other}: {}", said.body);
        assert_eq!(said.json()["ok"], false);
    }
    assert_eq!(reruns(&w), before + 1, "a refusal runs nothing");
}

mod controls_own {
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use std::fs;

    use common::chatworld::{chat, get, jira_with_create, open_started, serve_at, story};
    use common::ghworld::{mine, open_prs};
    use common::gitworld::{remote, BRANCH};
    use common::server::Server;
    use common::ticketworld::{check, say, setup, ticket, world_of, T0};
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
        let wait_on = |repo: &str, pr: u64, who: &str, what: &str, story: bool| {
            prw_answers::actions::WaitSet {
                pr: Server::pr(repo, pr),
                ticket: String::new(),
                who: who.into(),
                what: what.into(),
                link: String::new(),
                story,
            }
        };

        let held = server.wait_set(&wait_on(
            "orders",
            167,
            "Lena",
            "which orders count as gifts?",
            true,
        ));
        assert_eq!(held.code, 200, "{}", held.body);
        assert_eq!(held.json()["ok"], true);
        let card = w.s.prw(&["cards", "--json"]).json();
        assert_eq!(card["cards"][0]["wait"]["mark"]["who"], "Lena");
        assert_eq!(card["cards"][0]["merge"]["text"], "held: waits for Lena");

        for bad in [
            wait_on("orders", 167, "", "", false),
            wait_on("orders", 0, "Lena", "", false),
        ] {
            let refused = server.wait_set(&bad);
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
        let (w, _jira) = setup(&[ticket("PRJ-2121", "Add the gift flag to orders")]);
        let server = serve_at(&w, "chat", T0);
        let id = open_started(&server, "Chat", &json!({"about": "a retry flag"}));
        let session = session_id(Kind::Chat, &id, "", "");
        assert!(wait(|| w.session(session).is_some()), "its own session");

        let stopped = server
            .chat_press(&prw_answers::chat::ChatPress::Stop { id: id.clone() })
            .json();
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

        let closed = server
            .chat_press(&prw_answers::chat::ChatPress::Close { id: id.clone() })
            .json();
        assert_eq!(closed["ok"], true, "{closed}");
        assert_eq!(closed["chat"]["state"], "ended");
        assert_ne!(
            *chat(&server, &id)["messages"].as_array().unwrap(),
            Vec::<Value>::new()
        );
        let again = server
            .chat_press(&prw_answers::chat::ChatPress::Close { id })
            .json();
        assert_eq!(again["ok"], true, "closing twice is fine");

        let nobody = server.chat_press(&prw_answers::chat::ChatPress::Stop {
            id: "ffffffff".into(),
        });
        assert_eq!(nobody.json()["ok"], false, "{}", nobody.body);
        server.stop();
    }

    #[test]
    fn a_link_on_the_new_ticket_can_be_taken_off() {
        let mine = [story("PRJ-2121", "Add the gift flag to orders")];
        let jira = jira_with_create(&mine);
        let w = world_of(&jira, &[("acme/orders", "orders")]);
        let _remote = remote(&w.s);
        check(&w, T0);
        let server = serve_at(&w, "nt", T0);
        let id = open_started(&server, "Chat", &json!({"about": "retry"}));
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

        let unlink = |key: &str| {
            server.draft_press(
                &id,
                None,
                &prw_answers::newticket::DraftPress::Unlink { key: key.into() },
            )
        };
        let off = unlink("PRJ-2121").json();
        assert_eq!(off["ok"], true, "{off}");
        assert_eq!(links(&server), json!([]));
        let gone = unlink("PRJ-2121");
        assert_eq!(
            gone.json()["ok"],
            false,
            "a link that is not there: {}",
            gone.body
        );
        let odd = unlink("not a key");
        assert_eq!(odd.json()["ok"], false, "{}", odd.body);
        server.stop();
    }

    #[test]
    fn the_logs_folder_opens_through_the_systems_opener() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        let log = s.home().join("opened.log");
        let server = Server::start(&s, &[("PRW_OPEN_LOG", log.to_str().unwrap())]);
        let said = server
            .press_reveal(prw_answers::errors::Reveal::Logs)
            .json();
        assert_eq!(said["ok"], true, "{said}");
        let text = fs::read_to_string(&log).expect("the opener was asked");
        let opened: Value = serde_json::from_str(text.lines().next().unwrap()).unwrap();
        assert_eq!(opened["what"], "open");
        assert_eq!(opened["path"], s.state().join("logs").to_str().unwrap());
        server.stop();
    }
}
