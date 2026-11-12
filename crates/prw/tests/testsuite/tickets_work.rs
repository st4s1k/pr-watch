//! Ticket work, end to end: `prw` run as a program in the sandbox with the fake Jira, the fake claude and a real git
//! remote. Start picks the repo and makes a checkout of its own, the plan session speaks with `prw step | ask | unask |
//! question | decided | repo`, Build it goes on in the same conversation, Stop ends it and Resume brings it back with
//! the same id, and a reply to "Move to <repo>?" moves only on a yes or a repo's name.
use crate::common;

use common::gitworld;
use common::jiraworld::issue;
use common::ticketworld::{
    check, github, jira_of, kept, post, prompt, say, serve, setup, setup_with, setup_with_remote,
    stage, sub, ticket, world,
};
use common::{flag, tag_env, wait};
use serde_json::{json, Value};

const BUILD: &str = "API-5121-orders-build";

#[test]
fn start_picks_the_repo_the_title_names_and_the_session_goes_from_plan_to_build_and_back_from_a_stop(
) {
    let (w, _jira) = setup(&[ticket("API-5121", "Add the void flag to orders")]);
    let rules = w.s.state().join("instructions");
    std::fs::create_dir_all(&rules).unwrap();
    std::fs::write(
        rules.join("list.json"),
        r#"{"items": [{"id": 1, "where": "", "kind": "text", "value": "assertj"},
            {"id": 2, "where": "ops", "kind": "text", "value": "ops-only"}]}"#,
    )
    .unwrap();
    std::fs::write(rules.join("assertj.md"), "Use AssertJ\n").unwrap();
    std::fs::write(rules.join("ops-only.md"), "Ops only\n").unwrap();
    let server = serve(&w, "work");

    // your instructions are listed as they are
    let listed = server
        .get(&format!("/api/tickets/instructions?t={}", server.token))
        .json();
    assert_eq!(listed["items"][0]["text"], "Use AssertJ\n");
    assert_eq!(listed["repos"], json!(["ops", "orders"]));

    // Start: orders, not ops; a checkout of its own; the plan session hears the ticket and your rules for that repo
    let started = post(&server, "/api/tickets/start", &json!({"key": "API-5121"}));
    assert_eq!(started["ok"], true, "{started}");
    let id = ("API-5121-orders-plan", "work");
    assert_eq!(kept(&w, "API-5121")["state"], "read");
    let session = w.session(id.0).expect("the plan session");
    let folder = session["folder"].as_str().unwrap().to_string();
    assert!(folder.contains("orders-API-5121"), "{folder}");
    assert!(
        std::path::Path::new(&folder).join("a.txt").is_file(),
        "a checkout of main"
    );
    let first = prompt(&w, "work", 0);
    assert!(
        first.contains("Ticket API-5121: Add the void flag to orders"),
        "{first}"
    );
    assert!(first.contains("Repo: orders"), "{first}");
    let page = w.s.state().join("tickets/API-5121/instructions.md");
    assert!(
        first.contains(&page.display().to_string()),
        "the prompt names the page: {first}"
    );
    let rules = std::fs::read_to_string(&page).unwrap();
    assert!(rules.contains("Use AssertJ"), "{rules}");
    assert!(!rules.contains("Ops only"), "{rules}");
    let claude = session["claude"].clone();

    // a second Start is refused
    let again = post(&server, "/api/tickets/start", &json!({"key": "API-5121"}));
    assert_eq!(again["ok"], false);
    assert!(
        again["message"].as_str().unwrap().contains("already"),
        "{again}"
    );

    // the session's words show on its row
    assert_eq!(say(&w, id, &["step", "API-5121", "plan"]).code, 0);
    assert_eq!(stage(&w, "API-5121")["text"], "Planning · working");
    let wrong = say(&w, id, &["step", "API-5121", "build"]);
    assert_eq!(wrong.code, 2, "{}", wrong.out);
    assert_eq!(kept(&w, "API-5121")["state"], "plan", "nothing moved");
    assert_eq!(say(&w, id, &["step", "API-5121", "nonsense"]).code, 2);
    assert_eq!(
        say(&w, id, &["ask", "API-5121", "Which flag name?"]).code,
        0
    );
    assert_eq!(stage(&w, "API-5121")["asks"], "Which flag name?");
    assert_eq!(
        say(&w, id, &["ask", "API-5121", "again?"]).code,
        2,
        "one question at a time"
    );
    assert_eq!(
        say(
            &w,
            id,
            &["unask", "API-5121", "answered", "in", "the", "chat"]
        )
        .code,
        0
    );
    assert_eq!(stage(&w, "API-5121")["asks"], Value::Null);
    assert_eq!(
        say(&w, id, &["unask", "API-5121", "nothing"]).code,
        2,
        "no question is open"
    );
    let parts = w.s.home().join("q.json");
    std::fs::write(&parts, r#"{"parts": ["Is the flag nullable?"]}"#).unwrap();
    let asked = say(
        &w,
        id,
        &[
            "question",
            "API-5121",
            "--for",
            "ann",
            "--blocks",
            "none",
            "--file",
            parts.to_str().unwrap(),
        ],
    );
    assert_eq!(asked.code, 0, "{}", asked.err);
    assert!(asked.out.contains("question q1 for ann"), "{}", asked.out);
    assert!(
        say(&w, id, &["decided", "API-5121", "q1", "ann", "said", "no"])
            .out
            .contains("kept what you read of q1")
    );
    assert_eq!(say(&w, id, &["decided", "API-5121", "q9", "x"]).code, 2);

    // Build it with an old version is refused; with the right one the same conversation builds
    assert_eq!(say(&w, id, &["step", "API-5121", "planned"]).code, 0);
    let version = stage(&w, "API-5121")["version"].clone();
    let old = post(
        &server,
        "/api/tickets/build",
        &json!({"key": "API-5121", "version": "0"}),
    );
    assert_eq!(old["message"], "This ticket changed: reload");
    let built = post(
        &server,
        "/api/tickets/build",
        &json!({"key": "API-5121", "version": version}),
    );
    assert_eq!(built["ok"], true, "{built}");
    assert_eq!(kept(&w, "API-5121")["state"], "build");
    let sheet = w.sheet();
    let mine: Vec<&Value> = sheet
        .iter()
        .filter(|one| one["key"] == "API-5121")
        .collect();
    assert_eq!(
        mine.len(),
        2,
        "the plan's record stays, the build has its own"
    );
    let plan = mine.iter().find(|one| one["id"] == id.0).unwrap();
    assert_eq!(plan["kind"], "plan");
    assert_eq!(plan["state"], "ended");
    let build = mine.iter().find(|one| one["id"] == BUILD).unwrap();
    assert_eq!(build["kind"], "build");
    assert_eq!(build["claude"], claude);
    assert!(wait(|| w.state_of(BUILD) == "working"));
    let second = w.launches("work", 2).remove(1);
    let args = second["args"].as_array().unwrap();
    assert_eq!(flag(args, "--resume"), claude.as_str().unwrap());
    assert_eq!(flag(args, "--name"), BUILD);
    assert!(args.last().unwrap().as_str().unwrap().contains("Build it"));

    // Stop ends the session; Resume brings it back with the same id and memory
    let version = stage(&w, "API-5121")["version"].clone();
    let stopped = post(
        &server,
        "/api/tickets/stop",
        &json!({"key": "API-5121", "version": version}),
    );
    assert_eq!(stopped["ok"], true, "{stopped}");
    assert_eq!(kept(&w, "API-5121")["state"], "stopped");
    assert!(wait(|| w.state_of(BUILD) == "ended"));
    let version = stage(&w, "API-5121")["version"].clone();
    let resumed = post(
        &server,
        "/api/tickets/resume",
        &json!({"key": "API-5121", "version": version}),
    );
    assert_eq!(resumed["ok"], true, "{resumed}");
    assert_eq!(kept(&w, "API-5121")["state"], "read");
    assert!(wait(|| w.state_of(BUILD) == "working"));
    let third = w.launches("work", 3).remove(2);
    assert_eq!(
        flag(third["args"].as_array().unwrap(), "--resume"),
        claude.as_str().unwrap()
    );
    server.stop();
}

#[test]
fn a_reply_that_is_a_question_to_move_to_orders_moves_nothing_and_a_yes_moves_it() {
    let (w, _jira) = setup(&[ticket("API-7", "Fix the thing")]);
    let server = serve(&w, "move");
    let started = post(&server, "/api/tickets/start", &json!({"key": "API-7"}));
    assert_eq!(started["ok"], true, "{started}");
    let id = ("API-7-plan", "move");
    assert_eq!(
        stage(&w, "API-7")["repo"],
        "",
        "no repo named: the session picks"
    );
    assert!(prompt(&w, "move", 0).contains("No repo is picked yet"));

    let version = || stage(&w, "API-7")["version"].clone();
    assert_eq!(say(&w, id, &["ask", "API-7", "Move to orders?"]).code, 0);
    let why = post(
        &server,
        "/api/tickets/answer",
        &json!({"key": "API-7", "text": "why orders?", "version": version()}),
    );
    assert_eq!(why["ok"], true, "{why}");
    assert_eq!(stage(&w, "API-7")["repo"], "", "a question moves nothing");
    assert_eq!(
        stage(&w, "API-7")["asks"],
        Value::Null,
        "it is answered, and the session asks again"
    );
    let log = std::fs::read_to_string(w.log("move")).unwrap_or_default();
    assert!(
        wait(|| std::fs::read_to_string(w.log("move"))
            .is_ok_and(|text| text.contains("Your user asks"))),
        "{log}"
    );

    assert_eq!(say(&w, id, &["ask", "API-7", "Move to orders?"]).code, 0);
    let yes = post(
        &server,
        "/api/tickets/answer",
        &json!({"key": "API-7", "text": "yes", "version": version()}),
    );
    assert_eq!(
        yes["message"], "Moved to orders: its session starts there.",
        "{yes}"
    );
    assert_eq!(stage(&w, "API-7")["repo"], "orders");
    assert!(w.session(id.0).unwrap()["folder"]
        .as_str()
        .unwrap()
        .contains("orders-API-7"));
    w.launches("move", 2); // the session starts again there
    server.stop();
}

#[test]
fn the_session_moves_its_own_work_with_prw_repo_only_to_a_watched_other_repo() {
    let (w, _jira) = setup(&[ticket("API-8", "Fix the thing")]);
    let server = serve(&w, "repo");
    let said = post(&server, "/api/tickets/start", &json!({"key": "API-8"}));
    assert_eq!(said["ok"], true, "{said}");
    w.launches("repo", 1);
    let id = ("API-8-plan", "repo");
    let nowhere = say(&w, id, &["repo", "API-8", "nowhere"]);
    assert_eq!(nowhere.code, 2);
    assert!(
        nowhere.err.contains("not one of your repos"),
        "{}",
        nowhere.err
    );
    let moved = say(&w, id, &["repo", "API-8", "orders"]);
    assert_eq!(moved.code, 0, "{}", moved.err);
    assert_eq!(
        moved.out.trim(),
        "Moved to orders: its session starts there."
    );
    // a helper outlives the session: it closes the host and starts the conversation again in the new folder
    w.launches("repo", 2);
    assert_eq!(stage(&w, "API-8")["repo"], "orders");
    assert!(say(&w, id, &["repo", "API-8", "orders"])
        .err
        .contains("already"));
    server.stop();
}

#[test]
fn the_prs_of_a_ticket_pr_watch_started_get_auto_fix_and_auto_push_but_other_tickets_do_not() {
    let (w, _jira) = setup_with(
        &[
            ticket("API-5121", "Add the void flag to orders"),
            ticket("API-9", "Another orders thing"),
        ],
        json!({"auto_full": true}),
        None,
    );
    let server = serve(&w, "switch");
    let started = post(&server, "/api/tickets/start", &json!({"key": "API-5121"}));
    assert_eq!(started["ok"], true, "{started}");
    github(&w, &[(167, "API-5121", "open"), (168, "API-9", "open")]);
    check(&w, "2026-11-02T09:01:00Z");
    let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
    let on = |pr: &str, name: &str| -> Option<i64> {
        db.query_row(
            "SELECT value FROM switches WHERE key = ?1 AND name = ?2",
            [pr, name],
            |row| row.get(0),
        )
        .ok()
    };
    assert_eq!(on("orders#167", "auto_fix"), Some(1));
    assert_eq!(on("orders#167", "auto_push"), Some(1));
    assert_eq!(
        on("orders#168", "auto_fix"),
        None,
        "a ticket you started yourself"
    );
    server.stop();
}

const LATER: &str = "2026-11-02T09:05:00Z";

#[test]
fn a_claim_stops_the_ticket_and_its_session_is_refused_with_exit_3_until_you_let_go() {
    let (w, _jira) = setup(&[
        ticket("API-5121", "Add the void flag to orders"),
        ticket("API-8", "Fix orders"),
    ]);
    let server = serve(&w, "claim");
    let (args, log) = (w.log("claim-args"), w.log("claim"));
    let [a, b, c] = tag_env(&args, &log);
    let ctl =
        |word: &str, key: &str| w.run(&[("PR_WATCH_BY", "the board"), a, b, c], "", &[word, key]);

    // a claim before any start: Start keeps off it; the first claim stays
    let claimed = ctl("claim-ticket", "API-8");
    assert_eq!(claimed.code, 0, "{}", claimed.err);
    assert!(claimed.out.contains("API-8: claimed."), "{}", claimed.out);
    assert!(ctl("claim-ticket", "API-8")
        .out
        .contains("claimed already, by the board"));
    let refused = post(&server, "/api/tickets/start", &json!({"key": "API-8"}));
    assert_eq!(refused["ok"], false);
    assert!(refused["message"].as_str().unwrap().contains("claimed"));
    assert!(ctl("unclaim-ticket", "API-8").out.contains("let go"));
    assert!(ctl("unclaim-ticket", "API-8")
        .out
        .contains("nobody claimed it"));
    assert_eq!(ctl("claim-ticket", "nonsense").code, 2, "no Jira key");

    // a claim on a ticket at work: Not yours, its session ends, its words are refused with exit 3
    let started = post(&server, "/api/tickets/start", &json!({"key": "API-5121"}));
    assert_eq!(started["ok"], true, "{started}");
    let id = ("API-5121-orders-plan", "claim");
    let claude = w.session(id.0).unwrap()["claude"].clone();
    w.launches("claim", 1);
    assert_eq!(say(&w, id, &["step", "API-5121", "plan"]).code, 0);
    assert_eq!(ctl("claim-ticket", "API-5121").code, 0);
    assert_eq!(kept(&w, "API-5121")["state"], "not_yours");
    assert!(wait(|| w.state_of(id.0) == "ended"));
    assert_eq!(stage(&w, "API-5121")["text"], "Not yours · you claimed it");
    for words in [["step", "API-5121", "build"], ["ask", "API-5121", "Which?"]] {
        let run = say(&w, id, &words);
        assert_eq!(run.code, 3, "{words:?}: {}", run.err);
        assert!(run.err.contains("claimed"), "{}", run.err);
    }
    check(&w, LATER);
    assert_eq!(
        kept(&w, "API-5121")["state"],
        "not_yours",
        "it is yours in Jira, but you are on it"
    );

    // let go: the plan, and the same conversation goes on
    assert!(ctl("unclaim-ticket", "API-5121").out.contains("let go"));
    assert_eq!(kept(&w, "API-5121")["state"], "plan");
    assert!(wait(|| w.state_of(id.0) == "working"));
    let again = w.launches("claim", 2).remove(1);
    assert_eq!(
        flag(again["args"].as_array().unwrap(), "--resume"),
        claude.as_str().unwrap()
    );
    server.stop();
}

#[test]
fn a_subtask_that_goes_to_plan_when_its_sibling_ends_starts_its_plan_session_once() {
    let story = issue(
        "API-1",
        "The story",
        "Story",
        ("In Progress", "indeterminate"),
        Some("active"),
    );
    let mine = [
        story,
        sub("API-2", ("Done", "done"), "API-1"),
        sub("API-3", ("To Do", "new"), "API-1"),
    ];
    let jira = jira_of(&mine);
    let w = world(&jira);
    let _remote = gitworld::remote(&w.s);
    github(&w, &[(167, "API-2", "merged")]);
    let wait_for = w.run(
        &[],
        "",
        &[
            "state",
            "move",
            "step",
            "API-3",
            "wait",
            "--by",
            "session:t",
        ],
    );
    assert_eq!(wait_for.code, 0, "{}", wait_for.err);

    check(&w, LATER);
    assert_eq!(kept(&w, "API-3")["state"], "plan");
    assert!(wait(|| w.state_of("API-3-orders-plan") == "working"));
    let session = w.session("API-3-orders-plan").unwrap();
    assert!(session["folder"].as_str().unwrap().contains("orders-API-3"));
    check(&w, "2026-11-02T09:06:00Z");
    let of_it = |w: &common::World| {
        w.sheet()
            .into_iter()
            .filter(|one| one["key"] == "API-3")
            .count()
    };
    assert_eq!(of_it(&w), 1, "once");
}

/// The program of session `id` quits twice (a program that ends with no done is started again once): it is over.
fn quit(w: &common::World, id: (&str, &str)) {
    for _ in 0..2 {
        w.s.prw(&["send", id.0, "quit"]);
        assert!(wait(|| w.sessions().iter().all(|one| one["id"] != id.0)));
        assert_eq!(w.event(id.1, id.0, "end", "").code, 0);
    }
    assert_eq!(w.state_of(id.0), "ended");
}

/// API-5121 started in orders and walked to a PR that is open: (its session's id, its checkout), the session ended.
fn to_pr(
    w: &common::World,
    server: &common::server::Server,
) -> ((&'static str, &'static str), std::path::PathBuf) {
    let started = post(server, "/api/tickets/start", &json!({"key": "API-5121"}));
    assert_eq!(started["ok"], true, "{started}");
    let id = ("API-5121-orders-plan", "gone");
    let folder = std::path::PathBuf::from(w.session(id.0).unwrap()["folder"].as_str().unwrap());
    assert_eq!(say(w, id, &["step", "API-5121", "plan"]).code, 0);
    assert_eq!(say(w, id, &["step", "API-5121", "planned"]).code, 0);
    let build = (BUILD, "gone");
    // the ticket's version can move while the stage settles: a refused build is asked again with the new one
    assert!(wait(|| {
        let version = stage(w, "API-5121")["version"].clone();
        let asked = post(
            server,
            "/api/tickets/build",
            &json!({"key": "API-5121", "version": version}),
        );
        asked["ok"] == true
    }));
    assert!(wait(|| w.state_of(build.0) == "working"));
    assert_eq!(say(w, build, &["step", "API-5121", "test"]).code, 0);
    // `step pr` is said once the PR is open, as the session does after `pr-staged`
    github(w, &[(167, "API-5121", "open")]);
    check(w, LATER);
    assert_eq!(say(w, build, &["step", "API-5121", "pr"]).code, 0);
    assert_ne!(w.state_of(build.0), "ended", "its PR is open: it runs on");
    quit(w, build);
    (build, folder)
}

#[test]
fn a_tickets_checkout_goes_once_its_prs_closed_and_nothing_unsaved_is_in_it() {
    let (w, _jira) = setup(&[ticket("API-5121", "Add the void flag to orders")]);
    let server = serve(&w, "gone");
    let (_id, folder) = to_pr(&w, &server);
    assert!(folder.join(".git").exists(), "a PR is open: it stays");

    // closed: the ticket is over, but a change of yours is in the folder: it stays
    github(&w, &[(167, "API-5121", "closed")]);
    std::fs::write(folder.join("mine.txt"), "not pushed\n").unwrap();
    check(&w, "2026-11-02T09:06:00Z");
    assert_eq!(kept(&w, "API-5121")["state"], "over");
    check(&w, "2026-11-02T09:07:00Z");
    assert!(folder.join("mine.txt").is_file(), "a change is in it");

    // clean: it goes, and the ticket keeps its repo
    std::fs::remove_file(folder.join("mine.txt")).unwrap();
    check(&w, "2026-11-02T09:08:00Z");
    assert!(!folder.exists(), "removed");
    assert_eq!(stage(&w, "API-5121")["repo"], "orders");
    server.stop();
}

#[test]
fn a_tickets_checkout_stays_while_its_resumed_session_works_in_it() {
    let (w, _jira) = setup(&[ticket("API-5121", "Add the void flag to orders")]);
    let server = serve(&w, "gone");
    let (id, folder) = to_pr(&w, &server);
    github(&w, &[(167, "API-5121", "merged")]);
    check(&w, "2026-11-02T09:06:00Z");
    assert_eq!(kept(&w, "API-5121")["state"], "finishing");
    assert!(wait(|| w.state_of(id.0) == "working"));
    check(&w, "2026-11-02T09:07:00Z");
    assert!(folder.join(".git").exists(), "a session runs there");
    server.stop();
}

/// A ticket whose title names no repo and whose text uses these code names.
fn naming(key: &str, names: &str) -> Value {
    let mut one = ticket(key, "Retry the void");
    one["fields"]["description"] = json!({"type": "doc", "version": 1, "content": [{"type": "paragraph",
        "content": [{"type": "text", "text": format!("Change {names} in the handler.")}]}]});
    one
}

/// GitHub's code search: `repo` holds `name`.
fn code_in(repo: &str, name: &str) -> Value {
    json!({"args": ["search", "code"], "has": [name, repo], "stdout": r#"[{"path": "a/B.java"}]"#})
}

#[test]
fn start_picks_the_repo_whose_code_holds_the_names_the_ticket_uses_and_no_repo_when_two_do() {
    let (w, _jira) = setup(&[
        naming("API-31", "OrderService and void_flag"),
        naming("API-32", "PaymentGateway and LedgerEntry"),
    ]);
    w.s.world(
        &json!({"answers": [
            code_in("acme/orders", "OrderService"),
            code_in("acme/orders", "void_flag"),
            code_in("acme/orders", "PaymentGateway"),
            code_in("acme/ops", "LedgerEntry"),
            {"args": ["search", "code"], "stdout": "[]"},
        ]})
        .to_string(),
    );
    let server = serve(&w, "code");

    // two names of orders, none of ops: orders
    let one = post(&server, "/api/tickets/start", &json!({"key": "API-31"}));
    assert_eq!(one["ok"], true, "{one}");
    let first = prompt(&w, "code", 0);
    assert!(first.contains("Repo: orders"), "{first}");
    assert!(
        first.contains(&format!(
            "($WORK): {}",
            w.s.state().join("tickets/API-31").display()
        )),
        "{first}"
    );

    // one name in each repo: a tie is no pick, the session names the repo
    let two = post(&server, "/api/tickets/start", &json!({"key": "API-32"}));
    assert_eq!(two["ok"], true, "{two}");
    let second = prompt(&w, "code", 1);
    assert!(second.contains("No repo is picked yet"), "{second}");
    server.stop();
}

/// A session cannot fetch (the guard refuses it), so Resume fetches origin in the ticket's folder first: a session
/// taken up days later reads today's main.
#[test]
fn resume_fetches_origin_in_the_tickets_folder_before_its_session_goes_on() {
    let (w, _jira, remote) =
        setup_with_remote(&[ticket("API-5121", "Add the void flag to orders")]);
    let server = serve(&w, "fresh");
    let started = post(&server, "/api/tickets/start", &json!({"key": "API-5121"}));
    assert_eq!(started["ok"], true, "{started}");
    let plan = "API-5121-orders-plan";
    let folder = std::path::PathBuf::from(w.session(plan).unwrap()["folder"].as_str().unwrap());
    let version = stage(&w, "API-5121")["version"].clone();
    let stopped = post(
        &server,
        "/api/tickets/stop",
        &json!({"key": "API-5121", "version": version}),
    );
    assert_eq!(stopped["ok"], true, "{stopped}");
    assert!(wait(|| w.state_of(plan) == "ended"));

    let moved = remote.main_moves(&w.s, "later.txt", "main moved while it was stopped\n");
    let version = stage(&w, "API-5121")["version"].clone();
    let resumed = post(
        &server,
        "/api/tickets/resume",
        &json!({"key": "API-5121", "version": version}),
    );
    assert_eq!(resumed["ok"], true, "{resumed}");
    assert_eq!(
        gitworld::git(&w.s, &folder, &["rev-parse", "origin/main"]),
        moved
    );
    server.stop();
}
