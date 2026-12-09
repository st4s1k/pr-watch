use super::{Kind, Tool};

#[test]
fn every_stored_kind_word_parses_back_to_the_same_kind() {
    for kind in Kind::ALL {
        assert_eq!(Kind::parse(kind.word()), Some(kind));
    }
    assert_eq!(Kind::parse("its"), None);
}

#[test]
fn kind_binary_maps_review_to_pr_watch_and_others_to_ticket_workflow() {
    assert_eq!(Tool::parse("pr-watch"), Some(Tool::PrWatch));
    assert_eq!(Tool::parse("pr-watch.exe"), Some(Tool::PrWatch));
    assert_eq!(Tool::parse("ticket-workflow"), Some(Tool::TicketWorkflow));
    assert_eq!(
        Tool::parse("ticket-workflow.exe"),
        Some(Tool::TicketWorkflow)
    );
    assert_eq!(Tool::parse("prw"), None);
    for kind in Kind::ALL {
        let expected = if kind == Kind::Review {
            "pr-watch"
        } else {
            "ticket-workflow"
        };
        assert_eq!(kind.binary(), expected, "{kind:?}");
    }
}
