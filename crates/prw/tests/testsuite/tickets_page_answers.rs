//! The page's two answers keep the old app's shape, end to end: the ticket's card says where it is and whose move it is
//! (`say`, `owner`, `tone`: `ticketsubs.js` prints "owner say"), and the groups answer is a map by key
//! (`groupskeep.js` runs `Object.assign({}, got.tickets)` on it) whose `running` is true while a plan or build
//! session lives.
use crate::common;

use common::server::Server;
use common::ticketworld::{kept, post, row, serve, setup, ticket};
use common::World;
use serde_json::{json, Value};

const YOU: &str = "You:";
const NOT_YOU: &str = "Nothing for you now:";
const KEY: &str = "API-5121";

fn groups(server: &Server, keys: &str) -> Value {
    server
        .api(
            "GET",
            &format!("/api/tickets/groups?keys={keys}"),
            &json!({}),
        )
        .json()
}

fn step(w: &World, event: &str) {
    let by = if event == "build_it" {
        "you"
    } else {
        "session:t"
    };
    let run = w.run(&[], "", &["state", "move", "step", KEY, event, "--by", by]);
    assert_eq!(run.code, 0, "{event}: {}", run.err);
}

/// The card's three words now: (owner, say, tone).
fn said(w: &World) -> (String, String, String) {
    let card = row(w, KEY)["card"].clone();
    let text = |field: &str| card[field].as_str().unwrap_or("<missing>").to_string();
    (text("owner"), text("say"), text("tone"))
}

fn is(w: &World, owner: &str, say: &str, tone: &str) {
    assert_eq!(said(w), (owner.into(), say.into(), tone.into()));
}

#[test]
fn the_card_says_where_the_ticket_is_and_whose_move_it_is_at_each_step() {
    let (w, _jira) = setup(&[ticket(KEY, "Add the void flag to orders")]);
    let server = serve(&w, "page-says");
    assert_eq!(
        post(&server, "/api/tickets/start", &json!({"key": KEY}))["ok"],
        true
    );
    let begun = kept(&w, KEY)["state"].as_str().unwrap().to_string();
    let reads = "it reads the ticket and writes the plan.";
    is(
        &w,
        NOT_YOU,
        if begun == "plan" {
            "it writes the plan."
        } else {
            reads
        },
        "run",
    );

    step(&w, "plan");
    is(&w, NOT_YOU, "it writes the plan.", "run");

    std::fs::write(
        w.s.state().join("tickets").join(KEY).join("plan.md"),
        "Repo: orders\n- [done] A voided order is flagged\n- [planned] The flag is in the export\n",
    )
    .unwrap();
    step(&w, "written");
    is(
        &w,
        YOU,
        "its plan is ready, 2 criteria. Build it starts the build.",
        "you",
    );

    step(&w, "build_it");
    is(&w, NOT_YOU, "it builds the change, 1 of 2 criteria.", "run");

    step(&w, "test");
    is(&w, NOT_YOU, "it runs the repo's tests.", "run");

    step(&w, "pr_opened");
    is(&w, NOT_YOU, "it opens the PR.", "run");
    server.stop();
}

#[test]
fn a_question_and_a_stop_are_the_users_move() {
    let (w, _jira) = setup(&[ticket(KEY, "Add the void flag to orders")]);
    let server = serve(&w, "page-yours");
    assert_eq!(
        post(&server, "/api/tickets/start", &json!({"key": KEY}))["ok"],
        true
    );
    step(&w, "plan");
    let asked = w.run(
        &[("PR_WATCH_BACKGROUND", "t")],
        "",
        &["ask", KEY, "Which", "flag?"],
    );
    assert_eq!(asked.code, 0, "{}", asked.err);
    is(
        &w,
        YOU,
        "answer its question before it plans the build.",
        "you",
    );

    let stopped = post(&server, "/api/tickets/stop", &json!({"key": KEY}));
    assert_eq!(stopped["ok"], true, "{stopped}");
    is(
        &w,
        YOU,
        "you stopped it. Resume goes on from its plan.",
        "you",
    );
    server.stop();
}

#[test]
fn the_groups_answer_is_a_map_by_key_and_running_follows_the_session() {
    let (w, _jira) = setup(&[ticket(KEY, "Add the void flag to orders")]);
    let server = serve(&w, "page-groups");

    // before any session: a map, the key found, not running
    let before = groups(&server, KEY);
    assert!(before["tickets"].is_object(), "{before}");
    assert_eq!(before["tickets"][KEY]["running"], false);
    assert_eq!(before["tickets"][KEY]["card"], Value::Null);

    assert_eq!(
        post(&server, "/api/tickets/start", &json!({"key": KEY}))["ok"],
        true
    );
    // what groupsKeep.next does: Object.assign({}, got.tickets), then a PR looks its group up by key
    let got = groups(&server, &format!("{KEY},API-9999"));
    let found = got["tickets"].as_object().expect("a map by key");
    let group = &found[KEY];
    assert_eq!(group["key"], KEY);
    assert_eq!(group["running"], true, "a plan session lives");
    assert_eq!(group["card"]["stop"], true);
    assert_eq!(group["card"]["owner"], NOT_YOU);
    assert_eq!(group["listed"], true);
    // a key the read does not have keeps its key and link alone
    assert_eq!(found["API-9999"]["listed"], false);
    assert_eq!(found["API-9999"]["running"], false);
    assert_eq!(found["API-9999"]["story"], "API-9999");

    let stopped = post(&server, "/api/tickets/stop", &json!({"key": KEY}));
    assert_eq!(stopped["ok"], true, "{stopped}");
    assert_eq!(groups(&server, KEY)["tickets"][KEY]["running"], false);
    server.stop();
}
