use crate::ticketlines::{OwnerLine, PrState, RowButton, TicketNote};
use serde_json::{json, Value};

fn again<T: serde::de::DeserializeOwned + serde::Serialize>(said: &Value) -> Value {
    serde_json::to_value(serde_json::from_value::<T>(said.clone()).unwrap()).unwrap()
}

#[test]
fn an_owner_line_is_sent_in_the_shape_it_was_said() {
    for said in [
        json!({"kind": "waits", "tone": "", "label": "", "text": "Waits on a teammate", "href": null}),
        json!({"kind": "theirs", "tone": "", "text": "Dana", "title": "Not yours: PR Watch leaves it alone"}),
        json!({"kind": "pr", "text": "PR #4", "href": "#my-prs/orders/4"}),
        json!({"kind": "sub", "tone": null, "label": null, "text": "SHOP-2: PR #4", "href": "#my-prs/orders/4", "title": null}),
        json!({"tone": "run", "text": "orders #4 · open"}),
    ] {
        assert_eq!(again::<OwnerLine>(&said), said);
    }
}

#[test]
fn a_note_keeps_its_false_and_null_words_and_the_ones_it_has_no_field_for() {
    let said =
        json!({"state": "plan", "word": "Planned", "text": "", "reminded": null, "yours": false});
    assert_eq!(again::<TicketNote>(&said), said);
    let note: TicketNote = serde_json::from_value(said).unwrap();
    assert_eq!((note.state(), note.word("word")), ("plan", "Planned"));
}

#[test]
fn a_button_keeps_primary_false_and_leaves_out_a_title_it_never_had() {
    let said = json!({"label": "Start", "act": "start", "primary": false});
    assert_eq!(again::<RowButton>(&said), said);
}

#[test]
fn a_said_line_sends_a_changed_field_with_its_new_words() {
    let mut note: TicketNote =
        serde_json::from_value(json!({"text": "Planned by you", "yours": true})).unwrap();
    note.text.clear();
    note.parked = true;
    assert_eq!(
        serde_json::to_value(note).unwrap(),
        json!({"text": "", "yours": true, "parked": true})
    );
}

#[test]
fn a_line_built_in_code_sends_the_fields_it_always_sent() {
    let line = OwnerLine {
        tone: "you".into(),
        label: "You:".into(),
        text: "answer it".into(),
        ..OwnerLine::default()
    };
    assert_eq!(
        serde_json::to_value(line).unwrap(),
        json!({"kind": "", "tone": "you", "label": "You:", "text": "answer it", "href": ""})
    );
}

#[test]
fn a_said_field_of_the_wrong_type_does_not_read() {
    assert!(serde_json::from_value::<OwnerLine>(json!({"text": 5})).is_err());
    assert!(serde_json::from_value::<TicketNote>(json!({"yours": "yes"})).is_err());
}

#[test]
fn an_owner_line_keeps_its_pr_state() {
    let said = json!({"tone": "", "state": "merged", "text": "api #194 · merged"});
    let line: OwnerLine = serde_json::from_value(said.clone()).unwrap();
    assert_eq!(line.state, Some(PrState::Merged));
    assert_eq!(serde_json::to_value(line).unwrap(), said);
}
