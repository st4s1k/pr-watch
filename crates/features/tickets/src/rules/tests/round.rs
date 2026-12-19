use super::*;

fn asked(texts: &[&str]) -> Vec<One> {
    texts
        .iter()
        .map(|text| One {
            question: text.to_string(),
            ..One::default()
        })
        .collect()
}

fn sample_questions() -> Vec<Value> {
    RoundPlan::lines(&[
        One {
            question: "Which flag?".into(),
            recommended: "A nullable one".into(),
            why: "Orders may have none".into(),
        },
        One {
            question: "Where is it stored?".into(),
            recommended: String::new(),
            why: String::new(),
        },
    ])
    .unwrap()
    .1
}

#[test]
fn one_question_is_its_own_line_and_several_are_numbered() {
    assert_eq!(RoundPlan::lines(&asked(&["Which?"])).unwrap().0, "Which?");
    assert_eq!(
        RoundPlan::lines(&asked(&["A?", "B?"])).unwrap().0,
        "1. A? 2. B?"
    );
    assert_eq!(
        RoundPlan::lines(&asked(&[])).err(),
        Some(RoundError::EmptyRound)
    );
    assert_eq!(
        RoundPlan::lines(&asked(&["  "])).err(),
        Some(RoundError::QuestionLength)
    );
}

#[test]
fn marked_validates_bounds_recommendations_clears_and_answer_length() {
    let questions = sample_questions();
    let kept = vec![Value::Null; 2];

    assert_eq!(
        RoundPlan::marked(&questions, &kept, &[json!({"n": 5, "accept": true})], 500),
        Err(RoundError::NoSuchQuestion)
    );
    assert_eq!(
        RoundPlan::marked(&questions, &kept, &[json!({"n": 1, "accept": true})], 500),
        Err(RoundError::NoRecommended)
    );
    assert_eq!(
        RoundPlan::marked(&questions, &kept, &[json!({"n": 1, "text": "  "})], 500),
        Err(RoundError::AnswerLength)
    );

    let accepted =
        RoundPlan::marked(&questions, &kept, &[json!({"n": 0, "accept": true})], 500).unwrap();
    let shown = RoundPlan::shown(&questions, &accepted);
    assert_eq!(shown["round"][0]["said"], "Accepted: A nullable one");
    assert_eq!(shown["left"], 1);
    assert_eq!(shown["acceptAll"], false);

    let cleared = RoundPlan::marked(
        &questions,
        &accepted,
        &[json!({"n": 0, "clear": true})],
        500,
    )
    .unwrap();
    assert_eq!(
        RoundPlan::shown(&questions, &cleared)["round"][0]["said"],
        ""
    );

    let answered = RoundPlan::marked(
        &questions,
        &accepted,
        &[json!({"n": 1, "text": "In the orders table"})],
        500,
    )
    .unwrap();
    assert!(RoundPlan::all_marked(&answered));
    let composed = RoundPlan::composed(&questions, &answered);
    assert!(
        composed.contains("1. Which flag?\n   Accepted your recommended answer: A nullable one")
    );
    assert!(composed.contains("2. Where is it stored?\n   Their answer: In the orders table"));
}

#[test]
fn mirror_card_clears_unsent_partial_marks_when_closed_and_keeps_sent_or_open() {
    let questions = sample_questions();
    let partial = vec![
        json!({"text": "A nullable one", "accepted": true}),
        Value::Null,
    ];

    let open_card = RoundPlan::mirror_card(
        &questions,
        partial.clone(),
        true,
        false,
        "2026-11-02T09:00:00Z",
    );
    assert_eq!(open_card["open"], true);
    assert_eq!(open_card["at"], "");
    assert_eq!(open_card["items"][0]["said"], "Accepted: A nullable one");

    let unsent = RoundPlan::mirror_card(
        &questions,
        partial.clone(),
        false,
        false,
        "2026-11-02T09:00:00Z",
    );
    assert_eq!(unsent["open"], false);
    assert_eq!(unsent["items"][0]["said"], "");
    assert_eq!(unsent["items"][0]["accepted"], false);

    let sent = RoundPlan::mirror_card(&questions, partial, false, true, "2026-11-02T09:00:00Z");
    assert_eq!(sent["open"], false);
    assert_eq!(sent["at"], "2026-11-02T09:00:00Z");
    assert_eq!(sent["items"][0]["said"], "Accepted: A nullable one");
}

#[test]
fn reply_word_includes_ticket_and_reply() {
    let msg = RoundPlan::reply_word(
        "PRJ-3001",
        "1. Which flag?\n   Accepted your recommended answer: A nullable one",
    );
    assert!(msg.contains("PRJ-3001"));
    assert!(msg.contains("Accepted your recommended answer: A nullable one"));
}

#[test]
fn reply_word_contains_ticket_and_answers() {
    let msg = RoundPlan::reply_word("PRJ-1", "hi");
    assert!(msg.contains("PRJ-1 in PR Watch's chat"));
    assert!(msg.ends_with("Their reply in the chat covers the rest."));
}
