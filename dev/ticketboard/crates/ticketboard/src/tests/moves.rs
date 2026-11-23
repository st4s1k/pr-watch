use serde_json::{json, Value};

use super::*;
use crate::fake::fixture_board;

const URL: &str = "https://github.example/acme/acme-ledger/pull/44";
const RUN: &str = "https://github.example/acme/acme-ledger/actions/runs/950";
const TOLD: &str = "ABC-200 (Consumer of the revision) moved from In QA to Done, by qa.one. ABC-100 links ABC-200 as \"relates to\".";
const LEDGER: &str = " (Show the revision on the ledger page)";

/// The fixture's Jira card, as the program answers it for ABC-100.
fn card() -> Value {
    let mut card = fixture_board()["jira"].clone();
    card["story"] = json!("ABC-100");
    card
}

fn ticket<'a>(card: &'a mut Value, key: &str) -> &'a mut Value {
    card["tickets"]
        .as_array_mut()
        .expect("tickets")
        .iter_mut()
        .find(|t| t["key"] == key)
        .expect("the ticket")
}

fn moved(key: &str, status: &str) -> Value {
    let mut card = card();
    ticket(&mut card, key)["status"] = json!(status);
    card
}

fn pr(state: &str) -> Value {
    let run = if state.starts_with("deploy") { RUN } else { "" };
    json!({"number": 44, "url": URL, "repo": "acme-ledger", "title": "Show the revision on the ledger page",
        "base": "main", "state": state, "run": run})
}

/// The card with ABC-200's PRs as `prs`; none at all when GitHub did not answer.
fn with_prs(prs: Option<Vec<Value>>) -> Value {
    let mut card = card();
    let t = ticket(&mut card, "ABC-200");
    match prs {
        Some(list) => t["prs"] = json!(list),
        None => {
            t.as_object_mut().expect("a ticket").remove("prs");
        }
    }
    card
}

fn status_of(known: &Known, key: &str) -> Option<String> {
    known.status.get(key).cloned()
}

#[test]
fn a_linked_tickets_new_status_is_told_and_the_story_its_subtasks_and_the_first_read_are_not() {
    let none = Known::default();
    let (first, said) = moves(&none, &moved("ABC-200", "Done"));
    assert!(said.is_empty());
    assert_eq!(first.status.len(), 1); // learns the linked ones only
    assert_eq!(status_of(&first, "ABC-200").as_deref(), Some("Done"));
    let (seen, _) = moves(&none, &card());
    let mut workflow = moved("ABC-100", "Done");
    ticket(&mut workflow, "ABC-102")["status"] = json!("Done");
    assert!(moves(&seen, &workflow).1.is_empty()); // the workflow's own
    let (then, said) = moves(&seen, &moved("ABC-200", "Done"));
    assert_eq!(said, [TOLD.replace(", by qa.one", "")]); // who, only when the news says
    assert!(moves(&then, &moved("ABC-200", "Done")).1.is_empty()); // told once
    let mut by = moved("ABC-200", "Done");
    by["events"]
        .as_array_mut()
        .expect("events")
        .push(json!({"key": "ABC-200", "at": "11:50",
        "who": "qa.one", "kind": "change", "what": "status: In QA → Done", "url": ""}));
    assert_eq!(moves(&seen, &by).1, [TOLD]);
    let mut other = moved("ABC-200", "Done");
    other["story"] = json!("ABC-110");
    let (learned, said) = moves(&seen, &other);
    assert!(said.is_empty()); // another story: learns
    assert_eq!(learned.story, "ABC-110");
    for failed in [
        json!({"ok": false, "why": "no", "tickets": [], "events": [], "new": 0}),
        json!({"ok": true, "tickets": [], "events": [], "new": 0}), // no story
        Value::Null,
    ] {
        assert_eq!(moves(&seen, &failed), (seen.clone(), vec![])); // a failed read forgets nothing
    }
}

#[test]
fn what_a_linked_tickets_pr_did_in_a_few_words_and_nothing_while_it_only_deploys() {
    assert_eq!(pr_news(None, &pr("open")), "is a new PR, open");
    assert_eq!(
        pr_news(Some("open"), &pr("deploying")),
        "is merged into main"
    );
    assert_eq!(pr_news(Some("open"), &pr("merged")), "is merged into main");
    assert_eq!(
        pr_news(Some("deploying"), &pr("deployed")),
        "its deploy run on main ended green"
    );
    assert_eq!(
        pr_news(Some("open"), &pr("deployed")),
        "is merged into main, and its deploy run on main ended green"
    );
    assert_eq!(
        pr_news(Some("deploying"), &pr("deploy failed")),
        format!("its deploy run on main failed: {RUN}")
    );
    assert_eq!(
        pr_news(Some("open"), &pr("closed")),
        "is closed without merging"
    );
    assert_eq!(pr_news(Some("closed"), &pr("open")), "is open again");
    let quiet = [
        pr_news(Some("merged"), &pr("deploying")),
        pr_news(Some("deploy failed"), &pr("deploying")),
        pr_news(Some("open"), &pr("open")),
    ];
    assert_eq!(quiet, ["", "", ""]);
}

#[test]
fn a_linked_tickets_prs_change_is_told_and_its_first_prs_and_a_read_github_did_not_answer_only_learn(
) {
    let none = Known::default();
    let (seen, _) = moves(&none, &with_prs(Some(vec![pr("open")])));
    let first = with_prs(Some(vec![pr("deployed")]));
    assert!(moves(&none, &first).1.is_empty()); // the first read learns
    let link = " ABC-100 links ABC-200 as \"relates to\".";
    let (merged, said) = moves(&seen, &with_prs(Some(vec![pr("deploying")])));
    assert_eq!(
        said,
        [format!(
            "ABC-200's PR #44 in acme-ledger{LEDGER} is merged into main.{link}"
        )]
    );
    let (lost, said) = moves(&merged, &with_prs(None)); // GitHub did not answer
    assert!(said.is_empty());
    assert_eq!(lost.prs["ABC-200"][URL], "deploying");
    let (green, said) = moves(&lost, &with_prs(Some(vec![pr("deployed")])));
    assert_eq!(
        said,
        [format!(
            "ABC-200's PR #44 in acme-ledger{LEDGER} its deploy run on main ended green.{link}"
        )]
    );
    let mut other = pr("open");
    other["number"] = json!(45);
    other["url"] = json!(URL.replace("44", "45"));
    other["title"] = json!("Page tests");
    let both = with_prs(Some(vec![pr("deployed"), other]));
    assert_eq!(
        moves(&green, &both).1,
        [format!(
            "ABC-200's PR #45 in acme-ledger (Page tests) is a new PR, open.{link}"
        )]
    );
    let mut elsewhere = with_prs(Some(vec![pr("closed")]));
    elsewhere["story"] = json!("ABC-110");
    assert!(moves(&seen, &elsewhere).1.is_empty()); // another story: learns
}

#[test]
fn the_known_goes_out_and_comes_back_the_same() {
    let (known, _) = moves(&Known::default(), &with_prs(Some(vec![pr("open")])));
    assert_eq!(
        known.to_json(),
        json!({"story": "ABC-100", "status": {"ABC-200": "In QA"}, "prs": {"ABC-200": {URL: "open"}}})
    );
    assert_eq!(Known::of(&known.to_json()), known);
    assert_eq!(Known::of(&Value::Null), Known::default());
    assert_eq!(Known::of(&json!({"story": "ABC-1"})).story, "ABC-1"); // a missing part is empty
}

#[test]
fn the_word_takes_the_known_and_the_card_and_says_the_new_known_and_the_lines() {
    let ask = |known: &Value, card: &Value| json!({"known": known, "card": card}).to_string();
    let (seen, _) = moves(&Known::default(), &card());
    let line = word(&ask(&seen.to_json(), &moved("ABC-200", "Done"))).expect("an answer");
    assert!(line.ends_with('\n') && !line[..line.len() - 1].contains('\n'));
    let said: Value = serde_json::from_str(&line).expect("one JSON line");
    assert_eq!(said["said"], json!([TOLD.replace(", by qa.one", "")]));
    assert_eq!(said["known"]["status"]["ABC-200"], "Done");
    let first = word(&ask(&Value::Null, &card())).expect("a first read");
    let first: Value = serde_json::from_str(&first).expect("JSON");
    assert_eq!(first["said"], json!([]));
    assert_eq!(first["known"]["story"], "ABC-100");
    assert!(matches!(word("not json"), Err(Error::WrongCall)));
}
