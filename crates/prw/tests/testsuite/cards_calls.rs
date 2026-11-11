//! My PRs cards, part 4: what waits for your call, the debates of the findings, the changes handed to the fix session
//! and whether a check starts the private review by itself (dev/specs/rust-parity.md). `prw` runs as a program with the
//! fake gh.
use crate::common;
use crate::common::fixworld::{at, mine_github_with, my_card, thread, told, told_on, B};

use common::gitworld::kept;
use serde_json::Value;

fn finding_to(w: &common::World, id: &str, event: &str) {
    let job = kept(&w.s, "orders#167")["job"]
        .as_str()
        .unwrap_or("")
        .to_string();
    let by = if event == "fixed" {
        format!("session:{job}")
    } else {
        "you".into()
    };
    let call = [
        "state",
        "item",
        "orders#167",
        id,
        event,
        "--by",
        &by,
        "--job",
        &job,
    ];
    assert_eq!(at(w, B, &call).code, 0);
}

fn settle_of(card: &Value, id: &str) -> (String, String) {
    let line = &card["settle"]["findings"][id];
    (
        line["kind"].as_str().unwrap_or_default().into(),
        line["text"].as_str().unwrap_or_default().into(),
    )
}

#[test]
fn each_finding_has_the_line_of_where_its_debate_stands() {
    let kinds = [
        ("debate", ("debating", "debating")),
        ("agree", ("agreed", "your session builds it")),
        ("your_call", ("call", "your call · no agreement")),
        ("not_relevant", ("settled", "agreed: not a problem")),
        (
            "leave",
            ("left", "left as is: what stays open was not said"),
        ),
    ];
    for (event, (kind, text)) in kinds {
        let w = told();
        finding_to(&w, "f1", event);
        let card = my_card(&w, B);
        assert_eq!(
            settle_of(&card, "f1"),
            (kind.into(), text.into()),
            "{event}: {}",
            card["settle"]
        );
    }
}

#[test]
fn all_agreed_is_the_top_line_once_every_finding_is_fixed_and_nothing_else_is_open() {
    let w = told_on(|w| mine_github_with(w, vec![thread("PRRT_me", "me", "rename it")]));
    finding_to(&w, "f1", "agree");
    finding_to(&w, "f1", "fixed");
    let card = my_card(&w, B);
    assert_eq!(
        card["settle"]["top"], "all agreed · ready to push",
        "{}",
        card["settle"]
    );
    assert_eq!(
        settle_of(&card, "f1").1,
        "fixed, checked by the review",
        "{}",
        card["settle"]
    );
    assert_eq!(
        at(&w, B, &["change", "orders", "167", "use the new name"]).code,
        0
    );
    assert_eq!(
        my_card(&w, B)["settle"]["top"],
        "",
        "a handed change is open"
    );
}

#[test]
fn a_teammates_comment_your_session_left_to_you_is_a_call_with_its_label() {
    let w = told();
    let said = [
        "your-call",
        "orders",
        "167",
        "t-1",
        "it is a matter of taste",
    ];
    assert_eq!(at(&w, B, &said).code, 0);
    let calls = my_card(&w, B)["calls"].clone();
    assert_eq!(calls.as_array().map(Vec::len), Some(1), "{calls}");
    assert_eq!(calls[0]["id"], "c1", "{calls}");
    assert_eq!(
        calls[0]["text"], "c1 from ann: it is a matter of taste",
        "{calls}"
    );
    assert!(
        calls[0]["key"]
            .as_str()
            .unwrap_or("")
            .starts_with("comment:t-1:"),
        "{calls}"
    );
}

#[test]
fn a_handed_change_has_its_id_its_words_and_no_done_yet() {
    let w = told();
    assert_eq!(
        at(&w, B, &["change", "orders", "167", "use the new name"]).code,
        0
    );
    let handed = my_card(&w, B)["handed"][0].clone();
    assert_eq!(handed["id"], "h1", "{handed}");
    assert_eq!(handed["what"], "use the new name", "{handed}");
    assert!(
        handed["done"].is_null() && handed["closed"].is_null(),
        "{handed}"
    );
    assert!(handed["at"].is_string(), "{handed}");
}

#[test]
fn a_card_in_fixing_has_no_review_to_start_by_itself() {
    let card = my_card(&told(), B);
    assert_eq!(card["state"], "fixing", "{card}");
    assert!(
        card["queued"].is_null() && card["background"].is_null(),
        "{card}"
    );
    assert_eq!(card["startsByItself"], false, "{card}");
}

#[test]
fn an_open_comment_of_a_teammate_keeps_it_from_being_all_agreed() {
    let w = told();
    finding_to(&w, "f1", "agree");
    finding_to(&w, "f1", "fixed");
    assert_eq!(my_card(&w, B)["settle"]["top"], "");
}

#[test]
fn a_handed_change_left_as_is_says_left_as_is_and_not_done() {
    let w = told();
    assert_eq!(
        at(&w, B, &["change", "orders", "167", "use the new name"]).code,
        0
    );
    let left = at(
        &w,
        B,
        &[
            "settled",
            "orders",
            "167",
            "h1",
            "no-change",
            "the name stays",
        ],
    );
    assert_eq!(left.code, 0, "{}", left.err);
    let handed = my_card(&w, B)["handed"][0].clone();
    assert_eq!(handed["closed"], "left as is", "{handed}");
    assert!(handed["done"].is_null(), "{handed}");
}
