//! Start in my session and who is on a ticket, end to end: `prw serve` in the sandbox with the fake Jira, gh and claude.
//! A skill picked in Settings gives a row the ⋯ menu "Start in my session" (a story's or a ticket's own, never a
//! subtask's nor a Done ticket's); the press opens your own session on the ticket in your folder of its repo, with the
//! skill's first prompt and a claim, and the menu then offers Open terminal. A teammate's PR or a branch on origin that
//! names a ticket hides its Start and the row says who is on it; a press on Start is refused.
use crate::common;

use common::ghworld::{answer, node, open_prs_with};
use common::jiraworld::issue;
use common::ticketworld::{check, kept, post, row, serve, setup, sub, ticket};
use serde_json::{json, Value};

fn menu(label: &str, act: &str) -> Value {
    json!([{"label": label, "act": act}])
}

fn skill(home: &std::path::Path, name: &str) {
    let folder = home.join(".claude/skills").join(name);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("SKILL.md"), "---\nname: x\n---\n").unwrap();
}

#[test]
fn a_picked_skill_gives_a_row_start_in_my_session_and_the_press_opens_your_session_on_it() {
    let mut done = ticket("API-6", "Finished orders work");
    done["fields"]["status"] = json!({"name": "Done", "statusCategory": {"key": "done"}});
    let (w, _jira) = setup(&[
        ticket("API-1", "Add the void flag to orders"),
        ticket("API-2", "Plan this one orders"),
        ticket("API-5", "A story with subtasks orders"),
        sub("API-51", ("To Do", "new"), "API-5"),
        done,
    ]);
    skill(&w.s.home(), "my-style");
    std::fs::create_dir_all(w.s.home().join("Workspace/orders")).unwrap();
    let server = serve(&w, "mine");

    // no skill picked: no menu, and the press says where to pick
    assert_eq!(row(&w, "API-1")["menu"], json!([]));
    let refused = post(&server, "/api/tickets/mine", &json!({"key": "API-1"}));
    assert_eq!(refused["ok"], false, "{refused}");
    assert_eq!(
        refused["message"],
        "Pick your skill first: Settings › Tickets › Start in my session"
    );

    let picked = post(
        &server,
        "/api/tickets/instructions/mine",
        &json!({"skill": "my-style"}),
    );
    assert_eq!(picked["ok"], true, "{picked}");
    let start = menu("Start in my session", "mine");
    assert_eq!(row(&w, "API-1")["menu"], start);
    assert_eq!(row(&w, "API-5")["menu"], start, "a story");
    assert_eq!(row(&w, "API-51")["menu"], json!([]), "never a subtask");
    assert_eq!(row(&w, "API-6")["menu"], json!([]), "never a Done ticket");

    // a ticket PR Watch's own session is on: Stop it first
    let begun = post(&server, "/api/tickets/start", &json!({"key": "API-2"}));
    assert_eq!(begun["ok"], true, "{begun}");
    w.launches("mine", 1); // its plan session is up before the next one opens
    assert_eq!(row(&w, "API-2")["menu"], json!([]));
    let refused = post(&server, "/api/tickets/mine", &json!({"key": "API-2"}));
    assert_eq!(
        refused["message"],
        "PR Watch's session is on API-2: Stop it on its card first"
    );

    // the press: your session opens in your folder, with the skill's prompt, and the ticket is claimed
    let opened = post(&server, "/api/tickets/mine", &json!({"key": "API-1"}));
    assert_eq!(opened["ok"], true, "{opened}");
    let prompt = |launched: &Value| launched["args"].as_array().unwrap().last().unwrap().clone();
    let said: Vec<Value> = w.launches("mine", 2).iter().map(prompt).collect();
    assert!(
        said.contains(&json!("Use the my-style skill: let's work on API-1")),
        "{said:?}"
    );
    let yours = w
        .sessions()
        .into_iter()
        .find(|one| one["kind"] == "mine")
        .expect("your session is listed");
    assert_eq!(yours["key"], "API-1", "{yours}");
    assert_eq!(kept(&w, "API-1"), Value::Null, "PR Watch started no step");
    assert_eq!(
        row(&w, "API-1")["menu"],
        menu("Open terminal", "term"),
        "its session runs"
    );
    assert_eq!(
        row(&w, "API-1")["button"],
        json!({"act": "unclaim", "label": "Give back", "primary": false, "title": "PR Watch plans it again."}),
        "the claim can be given back"
    );
    // Open terminal on the row reaches that session
    let open = json!({"ticket": "API-1", "mine": true, "cols": 100, "rows": 30});
    let term = server.stream("/api/terminal/open", &open);
    assert!(term.head.starts_with("HTTP/1.1 200"), "{}", term.head);
    assert_eq!(
        term.header("x-terminal-session").as_deref(),
        yours["id"].as_str()
    );
    drop(term);
    let again = post(&server, "/api/tickets/mine", &json!({"key": "API-1"}));
    assert_eq!(again["ok"], false, "{again}");
    assert!(
        again["message"]
            .as_str()
            .unwrap()
            .starts_with("Your session on it runs already"),
        "{again}"
    );
    server.stop();
}

#[test]
fn a_teammates_pr_or_a_branch_on_origin_hides_start_says_who_and_refuses_the_press() {
    let progressing = issue(
        "API-2",
        "Working on orders API-2",
        "Story",
        ("In Progress", "indeterminate"),
        Some("active"),
    );
    let (w, _jira) = setup(&[
        ticket("API-1", "Add the void flag to orders"),
        progressing,
        ticket("API-3", "A teammate has orders"),
    ]);
    let refs = |names: &[&str]| {
        json!({"data": {"repository": {"refs": {"nodes": names.iter().map(|name| json!({"name": name})).collect::<Vec<_>>(),
            "pageInfo": {"hasNextPage": false, "endCursor": null}}}}})
        .to_string()
    };
    let by_ana = (40, node(40, "ana", "API-3 Do the thing", json!({})));
    open_prs_with(
        &w.s,
        &[by_ana],
        vec![
            answer(
                &["api", "graphql"],
                &["name=orders", "refPrefix"],
                refs(&["feature/api-2-void", "feature/api-20-other"]),
            ),
            answer(&["api", "graphql"], &["name=ops", "refPrefix"], refs(&[])),
        ],
    );
    check(&w, "2026-11-02T09:10:00Z");

    let start = json!({"label": "Start", "act": "start", "primary": false});
    assert_eq!(row(&w, "API-1")["button"], start, "nobody is on it");
    let branch = row(&w, "API-2");
    assert_eq!(branch["button"], Value::Null, "{branch}");
    assert_eq!(branch["now"]["kind"], "branch", "{branch}");
    assert_eq!(branch["now"]["text"], "Branch feature/api-2-void on origin");
    let mate = row(&w, "API-3");
    assert_eq!(mate["button"], Value::Null, "{mate}");
    assert_eq!(mate["now"]["kind"], "teammate", "{mate}");
    assert_eq!(mate["now"]["text"], "PR #40 by ana");
    assert_eq!(mate["now"]["href"], "#orders/40");

    let server = serve(&w, "who");
    let refused = post(&server, "/api/tickets/start", &json!({"key": "API-3"}));
    assert_eq!(refused["ok"], false, "{refused}");
    assert!(
        refused["message"]
            .as_str()
            .unwrap()
            .contains("PR #40 by ana"),
        "{refused}"
    );
    assert_eq!(kept(&w, "API-3"), Value::Null, "nothing moved");
    server.stop();
}
