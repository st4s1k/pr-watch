use super::*;

fn at(head: &str, reviewed: Option<&str>) -> Picture {
    Picture {
        head: head.parse().ok(),
        private_head: reviewed.and_then(|head| head.parse().ok()),
        ..Picture::default()
    }
}

fn marked(why: Why, head: Option<&str>) -> TicketMark {
    TicketMark {
        said: "ORD-5 edited".into(),
        head: head.map(Into::into),
        why,
    }
}

fn whole(reviewed: Option<&str>) -> ReadScope {
    ReadScope::Whole {
        reviewed: reviewed.map(Into::into),
    }
}

fn ticket(why: Why, head: Option<&str>) -> Marks {
    Marks {
        ticket: Some(marked(why, head)),
        ..Marks::default()
    }
}

fn since(head: &str) -> ChangedSince {
    ChangedSince {
        head_read: Some(head.into()),
    }
}

fn text() -> Marks {
    Marks {
        text: Some(since("abe13d0")),
        ..Marks::default()
    }
}

fn references() -> Marks {
    Marks {
        references: Some(since("abe13d0")),
        ..Marks::default()
    }
}

#[test]
fn with_no_mark_a_new_head_is_a_recheck_and_the_same_head_a_full_review() {
    let none = Marks::default();
    let of = |head, reviewed, by_hand| ReadScope::of(&at(head, reviewed), &none, by_hand);
    assert_eq!(of("abe13d0", None, ByHand::No), whole(None));
    for by_hand in [ByHand::No, ByHand::First] {
        assert_eq!(
            of("abe13d0", Some("abe13d0"), by_hand),
            whole(Some("abe13d0"))
        );
        assert_eq!(
            of("9ef10c3", Some("abe13d0"), by_hand),
            ReadScope::SincePush {
                reviewed: "abe13d0".into()
            }
        );
    }
}

#[test]
fn a_mark_with_its_head_is_a_recheck() {
    for why in [Why::Edited, Why::Decided] {
        let marks = ticket(why, Some("abe13d0"));
        let of = |head, by_hand| ReadScope::of(&at(head, None), &marks, by_hand);
        for by_hand in [ByHand::No, ByHand::First] {
            assert_eq!(
                of("abe13d0", by_hand),
                ReadScope::SameHead {
                    reviewed: "abe13d0".into(),
                    why
                }
            );
            assert_eq!(
                of("9ef10c3", by_hand),
                ReadScope::SincePush {
                    reviewed: "abe13d0".into()
                }
            );
        }
    }
}

#[test]
fn review_now_is_a_full_review_whatever_changed() {
    let changes = [
        ("ticket", None, ticket(Why::Edited, Some("abe13d0"))),
        ("decision", None, ticket(Why::Decided, Some("abe13d0"))),
        ("text", None, text()),
        ("references", None, references()),
        ("nothing marked", Some("abe13d0"), Marks::default()),
    ];
    for (changed, reviewed, marks) in changes {
        for head in ["abe13d0", "9ef10c3"] {
            assert_eq!(
                ReadScope::of(&at(head, reviewed), &marks, ByHand::Whole),
                whole(Some("abe13d0")),
                "{changed} at {head}"
            );
        }
    }
}

#[test]
fn a_change_of_only_the_text_or_the_references_at_the_head_read_is_a_short_pass() {
    for (marks, short) in [
        (text(), ReadScope::TextOnly),
        (references(), ReadScope::ReferencesOnly),
    ] {
        for by_hand in [ByHand::No, ByHand::First] {
            assert_eq!(ReadScope::of(&at("abe13d0", None), &marks, by_hand), short);
            assert_eq!(
                ReadScope::of(&at("9ef10c3", None), &marks, by_hand),
                whole(None),
                "another head"
            );
        }
    }
}

#[test]
fn two_changes_at_once_are_no_short_pass() {
    let both = Marks {
        references: Some(since("abe13d0")),
        ..text()
    };
    assert_eq!(
        ReadScope::of(&at("abe13d0", None), &both, ByHand::No),
        whole(None)
    );
    for short in [text(), references()] {
        let with_ticket = Marks {
            ticket: Some(marked(Why::Edited, Some("abe13d0"))),
            ..short
        };
        assert_eq!(
            ReadScope::of(&at("abe13d0", None), &with_ticket, ByHand::No),
            ReadScope::SameHead {
                reviewed: "abe13d0".into(),
                why: Why::Edited
            }
        );
    }
}

#[test]
fn a_mark_without_its_head_is_a_full_review() {
    let unread = || Some(ChangedSince { head_read: None });
    let marks = [
        ticket(Why::Edited, None),
        Marks {
            text: unread(),
            ..Marks::default()
        },
        Marks {
            references: unread(),
            ..Marks::default()
        },
    ];
    for marks in marks {
        assert_eq!(
            ReadScope::of(&at("abe13d0", None), &marks, ByHand::No),
            whole(None),
            "{marks:?}"
        );
    }
}
