use super::*;
use crate::fake::{fixture_asks, Fake, CWD, TICKETS};
use crate::jira::Card;
use crate::locate::Story;

const LATER: &str = "2026-11-05T12:30:00+0000";

/// The fixture with `change` made to its Jira.
fn jira_with(change: impl FnOnce(&mut Value)) -> Fake {
    let fake = Fake::new();
    let mut jira = fake.fact("jira");
    change(&mut jira);
    fake.with(json!({ "jira": jira }), Value::Null)
}

fn moved(key: &str, updated: &str) -> Fake {
    jira_with(|jira| jira["issues"][key]["updated"] = json!(updated))
}

/// The card the plugin holds: the fixture's, as the board gives it.
fn card() -> Value {
    let fake = Fake::new();
    match Story::locate(&fake, Path::new(CWD), "", Path::new(TICKETS)) {
        Ok(story) => Card::read(&fake, &story, &BTreeMap::new()).to_json(),
        Err(not) => panic!("no story: {}", not.why),
    }
}

fn ask(stamps: Value, kept: Value, tried: Value) -> Ask {
    let said = json!({"card": card(), "stamps": stamps, "kept": kept, "tried": tried});
    Ask::of(&said).expect("a card with a story row")
}

fn probe(fake: &Fake, ask: &Ask) -> Value {
    probed(fake, Path::new(CWD), ask).expect("Jira answers")
}

#[test]
fn a_changed_subtask_is_a_change_and_one_sync() {
    let said = probe(
        &moved("ABC-102", LATER),
        &ask(Value::Null, Value::Null, Value::Null),
    );
    assert_eq!(
        (&said["changed"], &said["sync"]),
        (&json!(true), &json!("saved"))
    );
    assert_eq!(said["own"]["ABC-102"], LATER);
    assert!(said["own"].get("ABC-200").is_none()); // a linked ticket is not the story's own
}

#[test]
fn nothing_changed_is_no_change_and_no_sync() {
    let said = probe(&Fake::new(), &ask(Value::Null, Value::Null, Value::Null));
    assert_eq!(
        (&said["changed"], &said["sync"]),
        (&json!(false), &json!("none"))
    );
}

#[test]
fn a_new_subtask_key_or_one_gone_is_a_change_once() {
    let added = jira_with(|jira| {
        let mut extra = jira["issues"]["ABC-103"].clone();
        extra["key"] = json!("ABC-104");
        extra["updated"] = json!("2026-11-05T12:31:00+0000");
        jira["issues"]["ABC-104"] = extra;
        jira["children"] = json!({"ABC-100": ["ABC-104"]});
    });
    let said = probe(&added, &ask(Value::Null, Value::Null, Value::Null));
    assert_eq!(
        (&said["changed"], &said["sync"]),
        (&json!(true), &json!("saved"))
    );
    let again = probe(
        &added,
        &ask(said["seen"].clone(), said["own"].clone(), Value::Null),
    );
    assert_eq!(
        (&again["changed"], &again["sync"]),
        (&json!(false), &json!("none"))
    );
    let gone = jira_with(|jira| {
        jira["issues"]
            .as_object_mut()
            .expect("issues")
            .remove("ABC-103");
    });
    let said = probe(&gone, &ask(Value::Null, Value::Null, Value::Null));
    assert_eq!(said["changed"], true);
}

#[test]
fn a_linked_ticket_that_changed_is_a_change_but_no_sync() {
    let said = probe(
        &moved("ABC-200", LATER),
        &ask(Value::Null, Value::Null, Value::Null),
    );
    assert_eq!(
        (&said["changed"], &said["sync"]),
        (&json!(true), &json!("none"))
    );
}

#[test]
fn a_kept_time_that_differs_runs_one_sync() {
    let own = probe(&Fake::new(), &ask(Value::Null, Value::Null, Value::Null))["own"].clone();
    let mut kept = own;
    kept["ABC-101"] = json!("2026-01-01T00:00:00+0000");
    let said = probe(&Fake::new(), &ask(Value::Null, kept, Value::Null));
    assert_eq!(said["sync"], "saved");
}

#[test]
fn a_failed_sync_waits_for_the_next_change() {
    let fails = |fake: Fake| fake.with(json!({"sync_fails": true}), Value::Null);
    let first = fails(moved("ABC-102", LATER));
    let said = probe(&first, &ask(Value::Null, Value::Null, Value::Null));
    assert_eq!(said["sync"], "failed");
    let again = probe(&first, &ask(Value::Null, Value::Null, said["own"].clone()));
    assert_eq!(again["sync"], "none"); // the same times: no new try
    let later = fails(moved("ABC-102", "2026-11-05T12:40:00+0000"));
    let said = probe(&later, &ask(Value::Null, Value::Null, said["own"].clone()));
    assert_eq!(said["sync"], "failed"); // moved again: tried again
}

#[test]
fn jira_not_answering_is_its_why_and_a_card_with_no_story_is_no_ask() {
    let none = Fake::new().with(json!({"jira": null}), Value::Null);
    let why = probed(
        &none,
        Path::new(CWD),
        &ask(Value::Null, Value::Null, Value::Null),
    );
    assert_eq!(
        why.expect_err("no Jira").to_string(),
        "No Jira credentials."
    );
    assert!(Ask::of(&json!({"card": {"tickets": [{"key": "ABC-1", "rel": "linked"}]}})).is_none());
    assert!(Ask::of(&json!({})).is_none());
}

#[test]
fn the_ask_the_hooks_make_is_taken_and_its_answer_has_the_keys_they_read() {
    let example = &fixture_asks()["jira-probe"];
    let ask = Ask::of(&example["ask"]).expect("the hooks' ask names a card with a story row");
    let said = probe(&Fake::new(), &ask);
    let mut keys: Vec<&String> = said.as_object().expect("an object").keys().collect();
    keys.sort();
    assert_eq!(json!(keys), example["answer"]);
}
