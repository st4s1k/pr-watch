use super::*;
use crate::action::Action;
use crate::wire::Args;
use prw_types::binary::Binary;

fn parsed<'a>(words: &'a [&'a str]) -> Action<'a> {
    Action::parse(words, &Args::parse(&[]).expect("no flags")).expect("a word of prw")
}

#[test]
fn a_ticket_word_parses_into_its_ticket_and_its_own_fields() {
    assert_eq!(
        parsed(&["claim-ticket", "SHOP-12"]),
        Action::Ticket(Ok(Ticket::Claim("SHOP-12")))
    );
    assert_eq!(
        parsed(&["step", "SHOP-12", "pr"]),
        Action::Ticket(Ok(Ticket::Step {
            key: "SHOP-12",
            step: "pr"
        }))
    );
    assert_eq!(
        parsed(&["step", "API-11", "waits-for", "API-12", "API-13"]),
        Action::Ticket(Ok(Ticket::WaitsFor {
            key: "API-11",
            siblings: &["API-12", "API-13"]
        }))
    );
    assert_eq!(
        parsed(&["ask", "SHOP-12", "which table", "which key"]),
        Action::Ticket(Ok(Ticket::Ask("SHOP-12")))
    );
    assert_eq!(
        parsed(&["unask", "SHOP-12", "found", "it"]),
        Action::Ticket(Ok(Ticket::Unask {
            key: "SHOP-12",
            why: &["found", "it"]
        }))
    );
    assert_eq!(
        parsed(&["decided", "SHOP-12", "3", "the note"]),
        Action::Ticket(Ok(Ticket::Decided {
            key: "SHOP-12",
            id: "3",
            read: &["the note"]
        }))
    );
    assert_eq!(
        parsed(&["decision", "SHOP-12", "no jq"]),
        Action::Ticket(Ok(Ticket::Decision {
            key: "SHOP-12",
            text: "no jq"
        }))
    );
    assert_eq!(
        parsed(&["ticket-needed-done", "SHOP-12", "3"]),
        Action::Ticket(Ok(Ticket::NeededDone {
            key: Some("SHOP-12"),
            id: "3"
        }))
    );
    assert_eq!(
        parsed(&["ticket-needed-done", "3"]),
        Action::Ticket(Ok(Ticket::NeededDone { key: None, id: "3" }))
    );
}

#[test]
fn a_ticket_word_in_a_wrong_shape_parses_into_the_usage_line_and_keeps_a_ticket_to_check() {
    for words in [
        &["claim-ticket"][..],
        &["yield", "SHOP-12"],
        &["pr-staged", "SHOP-12", "more"],
        &["step"],
        &["ask"],
        &["unask", "SHOP-12"],
        &["question"],
        &["decided", "SHOP-12", "3"],
        &["repo", "SHOP-12"],
        &["ticket-needed"],
        &["ticket-needed-done"],
    ] {
        assert_eq!(
            parsed(words),
            Action::Ticket(Err(usage(Binary::said(USAGE)))),
            "{words:?}"
        );
    }
    for words in [
        &["step", "SHOP-12"][..],
        &["step", "SHOP-12", "waits-for"],
        &["step", "SHOP-12", "pr", "more"],
        &["question", "SHOP-12", "more"],
    ] {
        assert_eq!(
            parsed(words),
            Action::Ticket(Ok(Ticket::Wrong {
                key: "SHOP-12",
                how: usage(Binary::said(USAGE))
            })),
            "{words:?}"
        );
    }
}

#[test]
fn yield_hands_a_ticket_back_and_the_old_word_own_is_gone() {
    assert_eq!(
        parsed(&["yield", "SHOP-12", "a walk by hand"]),
        Action::Ticket(Ok(Ticket::Own {
            key: "SHOP-12",
            why: "a walk by hand"
        }))
    );
    assert!(Action::parse(
        &["own", "SHOP-12", "why"],
        &Args::parse(&[]).expect("no flags")
    )
    .is_none());
}
