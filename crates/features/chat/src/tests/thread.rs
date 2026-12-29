use super::*;
use serde_json::json;

fn say(n: i64, at: &str, who: &str, kind: &str) -> Value {
    json!({"n": n, "at": at, "who": who, "kind": kind, "text": "words", "fields": {}})
}

fn chat() -> Value {
    json!({"id": "ab12cd34", "view": "", "settles": ["status", "pr-ready"],
        "buttons": {"plan": ["Build it"], "ticket-needed": ["Open a ticket…", "Chat about it", "Not needed"]}})
}

fn worded(chat: &Value, mut messages: Vec<Value>) -> Vec<Value> {
    Thread::worded(chat, &mut messages, &BTreeMap::new());
    messages
}

fn worded_with(
    chat: &Value,
    mut messages: Vec<Value>,
    asks: &BTreeMap<String, bool>,
) -> Vec<Value> {
    Thread::worded(chat, &mut messages, asks);
    messages
}

fn ticket_needed(n: i64, id: &str) -> Value {
    json!({"n": n, "at": "2026-10-20T01:50:00Z", "who": "session", "kind": "ticket-needed", "text": "words", "fields": {"id": id}})
}

#[test]
fn a_message_of_the_same_sender_within_five_minutes_follows_the_one_before_closely() {
    let thread = worded(
        &chat(),
        vec![
            say(1, "2026-10-20T01:50:00Z", "session", "say"),
            say(2, "2026-10-20T01:54:59Z", "session", "say"),
            say(3, "2026-10-20T02:00:00Z", "session", "say"),
            say(4, "2026-10-20T02:01:00Z", "you", "say"),
        ],
    );
    let run: Vec<bool> = thread.iter().map(|one| one["run"] == true).collect();
    assert_eq!(
        run,
        [false, true, false, false],
        "the first has none before it; 5 minutes apart and another sender sit apart"
    );
}

#[test]
fn a_line_of_the_app_or_a_change_never_joins_a_bubble() {
    for kind in ["changed", "switched", "edited"] {
        let thread = worded(
            &chat(),
            vec![
                say(1, "2026-10-20T01:50:00Z", "session", "say"),
                say(2, "2026-10-20T01:51:00Z", "session", kind),
                say(3, "2026-10-20T01:52:00Z", "session", "say"),
            ],
        );
        assert_eq!(thread[1]["run"], false, "{kind}");
        assert_eq!(thread[2]["run"], false, "{kind}");
    }
}

#[test]
fn a_card_keeps_its_buttons_until_a_message_of_yours_or_one_that_settles_it_follows() {
    let open = worded(
        &chat(),
        vec![say(1, "2026-10-20T01:50:00Z", "session", "plan")],
    );
    assert_eq!(open[0]["settled"], false);
    assert_eq!(open[0]["buttons"], json!(["Build it"]));

    for (who, kind) in [("you", "say"), ("app", "status"), ("session", "pr-ready")] {
        let thread = worded(
            &chat(),
            vec![
                say(1, "2026-10-20T01:50:00Z", "session", "plan"),
                say(2, "2026-10-20T01:51:00Z", who, kind),
            ],
        );
        assert_eq!(thread[0]["settled"], true, "{who} {kind} ends the wait");
        assert_eq!(thread[0]["buttons"], json!([]), "{who} {kind}");
    }
}

#[test]
fn a_chat_whose_cards_are_acted_on_elsewhere_gives_no_buttons() {
    let mut elsewhere = chat();
    elsewhere["view"] = json!("ticket-draft");
    elsewhere["buttons"] = json!({"draft": ["Create in Jira…"]});
    let thread = worded(
        &elsewhere,
        vec![say(1, "2026-10-20T01:50:00Z", "session", "draft")],
    );
    assert_eq!(thread[0]["buttons"], json!([]));
}

#[test]
fn the_working_line_says_the_sessions_own_last_words_else_what_its_log_shows() {
    let working = say(2, "2026-10-20T01:56:00Z", "session", "working");
    let mut own = working.clone();
    own["text"] = json!("Reading the ticket");
    let said = [say(1, "2026-10-20T01:50:00Z", "session", "say"), own];
    assert_eq!(
        Thread::working(&said, "reading the code"),
        "Reading the ticket",
        "its own words come first"
    );
    let earlier = [working, say(3, "2026-10-20T01:57:00Z", "session", "say")];
    assert_eq!(
        Thread::working(&earlier, "reading the code"),
        "Reading the code",
        "a working message that is not the last gives its words up; the log's first letter is up"
    );
    assert_eq!(Thread::working(&[], ""), "");
}

#[test]
fn a_ticket_needed_card_settles_by_its_own_ask_state_independent_of_other_cards() {
    let mut asks = BTreeMap::from([("ask1".to_string(), false), ("ask2".to_string(), true)]);
    let thread = worded_with(
        &chat(),
        vec![
            ticket_needed(1, "ask1"),
            ticket_needed(2, "ask2"),
            say(3, "2026-10-20T01:51:00Z", "you", "say"),
        ],
        &asks,
    );
    assert_eq!(thread[0]["settled"], json!(true));
    assert_eq!(thread[0]["buttons"], json!([]));
    assert_eq!(thread[1]["settled"], json!(false));
    assert_eq!(
        thread[1]["buttons"],
        json!(["Open a ticket…", "Chat about it", "Not needed"])
    );

    asks.insert("ask1".to_string(), true);
    asks.insert("ask2".to_string(), false);
    let reopened = worded_with(
        &chat(),
        vec![ticket_needed(1, "ask1"), ticket_needed(2, "ask2")],
        &asks,
    );
    assert_eq!(reopened[0]["settled"], json!(false));
    assert_eq!(
        reopened[0]["buttons"],
        json!(["Open a ticket…", "Chat about it", "Not needed"])
    );
    assert_eq!(reopened[1]["settled"], json!(true));
    assert_eq!(reopened[1]["buttons"], json!([]));
}

#[test]
fn a_ticket_needed_card_without_a_known_ask_id_falls_back_to_later_messages() {
    let asks = BTreeMap::from([("known".to_string(), false)]);
    for id in ["", "missing"] {
        let open = worded_with(&chat(), vec![ticket_needed(1, id)], &asks);
        assert_eq!(open[0]["settled"], json!(false), "{id}");
        assert_eq!(
            open[0]["buttons"],
            json!(["Open a ticket…", "Chat about it", "Not needed"]),
            "{id}"
        );

        let settled = worded_with(
            &chat(),
            vec![
                ticket_needed(1, id),
                say(2, "2026-10-20T01:51:00Z", "you", "say"),
            ],
            &asks,
        );
        assert_eq!(settled[0]["settled"], json!(true), "{id}");
        assert_eq!(settled[0]["buttons"], json!([]), "{id}");
    }
}
