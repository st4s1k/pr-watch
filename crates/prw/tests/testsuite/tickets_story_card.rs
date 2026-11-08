//! A story's card says each thing once (the maintainer's My tickets, 2026-11-07): a subtask keeps its own button and the
//! story has none; the PR line counts a PR whose kept state is merged although its picture is stale; the story's header
//! shows the owner line of its subtask in work, with the key, and nothing when none is open; a closed subtask says
//! "Nothing left" and no line puts a full stop before its dot. `prw` runs as a program with the fake Jira, gh and claude;
//! the words the page draws are read from the gallery in headless Chrome.
use crate::common;

use common::browser;
use common::jiraworld::issue;
use common::server::Server;
use common::ticketworld::{
    check, check_with, github, jira_of, post, row, say, serve, setup_with, sub, world, T0,
};
use common::{wait, World, PRW};
use serde_json::{json, Value};
use testkit::Sandbox;

const STORY: &str = "API-1";
const SUB: &str = "API-24";
const TAG: &str = "storycard";
const ID: &str = "API-24-plan";

/// A story with one subtask whose plan session ended twice with no Stop of yours: the subtask's row says "Its session
/// ended" and offers Resume (a story's subtask whose session ended twice).
fn ended_subtask() -> (World, Server) {
    let (w, _jira) = setup_with(
        &[
            issue(
                STORY,
                "The story",
                "Story",
                ("In Progress", "indeterminate"),
                Some("active"),
            ),
            sub(SUB, ("In Progress", "indeterminate"), STORY),
        ],
        json!({"auto_plan": true}),
        None,
    );
    github(&w, &[]);
    let server = serve(&w, TAG);
    let started = post(&server, "/api/tickets/start", &json!({"key": SUB}));
    assert_eq!(started["ok"], true, "{started}");
    w.launches(TAG, 1);
    assert_eq!(say(&w, (ID, TAG), &["step", SUB, "plan"]).code, 0);
    // the end word twice (the hook started it again once): left ended
    for _ in 0..2 {
        w.s.prw(&["send", ID, "quit"]);
        assert!(wait(|| w.sessions().iter().all(|one| one["id"] != ID)));
        let ended = w.event(TAG, ID, "end", "");
        assert_eq!(ended.code, 0, "{}{}", ended.out, ended.err);
        check_with(&w, "2026-11-02T09:01:00Z", TAG);
    }
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert_eq!(w.state_of(ID), "ended");
    (w, server)
}

#[test]
fn a_subtask_whose_session_ended_keeps_its_resume_and_the_story_has_no_button() {
    let (w, server) = ended_subtask();
    assert_eq!(
        row(&w, SUB)["button"],
        json!({"label": "Resume", "act": "start", "primary": false}),
        "the subtask's own button stays in its line"
    );
    assert_eq!(
        row(&w, STORY)["button"],
        Value::Null,
        "a story draws no Resume of its own"
    );
    server.stop();
}

#[test]
fn the_storys_header_shows_the_owner_line_of_its_subtask_in_work_with_the_key() {
    let (w, server) = ended_subtask();
    let now = row(&w, STORY)["now"].clone();
    assert_eq!(now["label"], "You:", "{now}");
    assert_eq!(now["tone"], "you", "{now}");
    assert_eq!(
        now["text"],
        format!("{SUB}: its session ended. Resume goes on from its plan."),
        "{now}"
    );
    server.stop();
}

#[test]
fn the_storys_header_says_nothing_when_no_subtask_is_open() {
    let family = [
        issue(
            "API-1",
            "The story",
            "Story",
            ("In Progress", "indeterminate"),
            Some("active"),
        ),
        sub("API-2", ("Done", "done"), "API-1"),
    ];
    let jira = jira_of(&family);
    let w = world(&jira);
    check(&w, T0);
    assert_eq!(row(&w, "API-1")["now"], Value::Null);
}

/// The PRs of API-2 and API-3 open; then the kept state of a PR is moved to merged as PR Watch's own merge leaves it:
/// the picture still says open (a stored row: picture merged false, state merged by check).
#[test]
fn a_pr_whose_kept_state_is_merged_counts_as_merged_in_the_storys_line() {
    let family = [
        issue(
            "API-1",
            "The story",
            "Story",
            ("In Progress", "indeterminate"),
            Some("active"),
        ),
        sub("API-2", ("Done", "done"), "API-1"),
        sub("API-3", ("In Progress", "indeterminate"), "API-1"),
    ];
    let jira = jira_of(&family);
    let w = world(&jira);
    github(&w, &[(167, "API-2", "open"), (168, "API-3", "open")]);
    check(&w, "2026-11-02T09:01:00Z");
    let merge = |pr: &str| {
        let run = w.run(
            &[],
            "",
            &["state", "move", "pr", pr, "merged", "--by", "check"],
        );
        assert_eq!(run.code, 0, "{}", run.err);
    };
    merge("orders#167");
    let line = row(&w, "API-1")["stage"]["text"]
        .as_str()
        .unwrap_or("")
        .to_string();
    assert!(line.starts_with("PRs open · 1 of 2 merged"), "{line}");
    merge("orders#168");
    let line = row(&w, "API-1")["stage"]["text"]
        .as_str()
        .unwrap_or("")
        .to_string();
    assert_eq!(line, "2 PRs merged");
}

/// A figure of the page's own gallery states, drawn by its component's code, read by `script` (`drawn(part, state)`).
fn gallery(script: &str) -> Option<Value> {
    let s = Sandbox::new(PRW);
    s.config(r#"{"me": "me", "repos": [{"repo": "acme/api", "name": "api"}]}"#);
    let server = Server::start(&s, &[]);
    let script = format!(
        "const drawn = (part, state) => {{ const el = document.createElement('div'); document.body.append(el);
          parts[part].draw(el, parts[part].states[state]); return el; }};\n{script}"
    );
    let got = browser::run(&server, "/gallery", &script);
    server.stop();
    got
}

#[test]
fn a_closed_subtask_always_says_nothing_left_and_no_line_has_a_full_stop_before_its_dot() {
    let Some(got) = gallery(
        r#"const says = [...drawn('ticketsubs', 'closed ones, a comment and no session').querySelectorAll('.s2')];
        return Object.fromEntries(says.map(s => [s.dataset.key, s.querySelector('.says').textContent]));"#,
    ) else {
        return;
    };
    assert_eq!(
        got["API-213"], "Nothing left · 1 comment",
        "closed, with a card: {got}"
    );
    assert_eq!(got["API-214"], "Nothing left", "closed, no card: {got}");
    assert_eq!(got["API-215"], "No session on it", "{got}");
    assert_eq!(
        got["API-216"], "You: its session ended. Resume goes on from its plan · 2 comments",
        "{got}"
    );
}

#[test]
fn a_story_with_subtasks_and_no_owner_line_shows_no_session_line_but_a_ticket_without_subtasks_does(
) {
    let Some(got) = gallery(
        r#"const said = (el, key) => (el.querySelector(`.tkrow[data-key="${key}"] .tkl2`) || {}).textContent;
        const story = drawn('mytickets', 'a story with no session opened');
        const alone = drawn('mytickets', 'a ticket with nothing in its card: no chevron');
        return {story: said(story, 'API-222'), alone: said(alone, 'API-198')};"#,
    ) else {
        return;
    };
    assert_eq!(got["story"], "", "{got}");
    assert_eq!(got["alone"], "No session on it", "{got}");
}
