use super::*;

#[test]
fn settled_rule_validates_threads_items_and_riders() {
    assert!(
        SettledRule::validate_request(Outcome::NoChange, "", false, false, false, "o#1").is_err()
    );
    assert!(SettledRule::validate_request(Outcome::Fixed, "", false, true, false, "o#1").is_ok());
    assert!(SettledRule::validate_request(Outcome::NoCode, "", false, true, false, "o#1").is_err());
    assert!(SettledRule::validate_request(Outcome::Fixed, "", true, false, false, "o#1").is_err());

    let msg_err = SettledRule::thread_word(&SettleThreadSnap {
        thread_id: "t-1".into(),
        outcome: Outcome::Fixed,
        has_reply: true,
        commit_message: CommitMessageSnap {
            about: true,
            reworded: false,
            moved: false,
        },
    })
    .unwrap_err();
    assert!(msg_err.line.contains("--message-file"), "{}", msg_err.line);

    let item = SettleItemSnap {
        key: "o#1".into(),
        id: "h1".into(),
        kind: "change".into(),
        state: Some(Item::Open),
        word: "Open".into(),
        version: 1,
        about_description: false,
        edited_kept: false,
        debate_to_you: None,
        said: String::new(),
        rider: Some(RiderSnap {
            id: "f1".into(),
            state: Some(Item::Open),
            version: 1,
        }),
    };
    let (dec, line) =
        SettledRule::decide_item(&item, Outcome::NoCode, "redrafted", "fix-1", None, 100).unwrap();
    assert_eq!(line, "h1 done");
    assert_eq!(dec.changes.len(), 5);
    assert_eq!(dec.actions, vec![SettleAction::ClosedRider("f1".into())]);

    let (nc_dec, _) = SettledRule::decide_item(
        &SettleItemSnap {
            state: Some(Item::Open),
            rider: Some(RiderSnap {
                id: "f1".into(),
                state: Some(Item::Open),
                version: 1,
            }),
            ..item
        },
        Outcome::NoChange,
        "why",
        "fix-1",
        None,
        100,
    )
    .unwrap();
    assert_eq!(nc_dec.actions, Vec::<SettleAction>::new());

    let done_err = SettledRule::decide_item(
        &SettleItemSnap {
            key: "o#1".into(),
            id: "f1".into(),
            kind: "finding".into(),
            state: Some(Item::Done),
            word: "Done".into(),
            version: 2,
            about_description: false,
            edited_kept: false,
            debate_to_you: None,
            said: String::new(),
            rider: None,
        },
        Outcome::Fixed,
        "why",
        "fix-1",
        Some("fix.diff"),
        100,
    )
    .unwrap_err();
    assert!(
        done_err.line.contains("nothing to fix"),
        "{}",
        done_err.line
    );
}

#[test]
fn only_a_fix_owes_words() {
    let owing = |outcome| SettledRule::validate_request(outcome, "why", false, false, true, "o#1");
    assert!(owing(Outcome::Fixed).unwrap_err().line.contains("--words"));
    assert!(owing(Outcome::NoCode).is_ok());
    assert!(owing(Outcome::NoChange).is_ok());
}

#[test]
fn only_an_item_still_waiting_on_an_answer_can_be_closed() {
    for open in [Item::Open, Item::Asked, Item::Debating] {
        assert!(SettledRule::is_closable(Some(open)), "{open:?}");
    }
    for settled in [
        Item::Agreed,
        Item::FixedLocally,
        Item::Staged,
        Item::Pushed,
        Item::Done,
        Item::NotRelevant,
        Item::LeftAsIs,
        Item::YourCall,
    ] {
        assert!(!SettledRule::is_closable(Some(settled)), "{settled:?}");
    }
    assert!(!SettledRule::is_closable(None));
}

#[test]
fn a_finding_is_open_until_it_is_staged_pushed_or_closed() {
    for open in [
        Item::Open,
        Item::Asked,
        Item::Debating,
        Item::Agreed,
        Item::FixedLocally,
        Item::YourCall,
    ] {
        assert!(SettledRule::is_open_finding(Some(open)), "{open:?}");
    }
    for closed in [
        Item::Staged,
        Item::Pushed,
        Item::Done,
        Item::NotRelevant,
        Item::LeftAsIs,
    ] {
        assert!(!SettledRule::is_open_finding(Some(closed)), "{closed:?}");
    }
    assert!(!SettledRule::is_open_finding(None));
}

#[test]
fn not_mine_drafts_no_reply_and_otherwise_reads_not_changed() {
    let thread = |has_reply: bool| SettleThreadSnap {
        thread_id: "t-1".into(),
        outcome: Outcome::NotMine,
        has_reply,
        commit_message: CommitMessageSnap {
            about: false,
            reworded: false,
            moved: false,
        },
    };
    assert!(SettledRule::thread_word(&thread(true)).is_err());
    assert_eq!(
        SettledRule::thread_word(&thread(false)).unwrap(),
        "not changed"
    );
}

#[test]
fn the_said_note_is_the_why_or_else_the_outcome_word() {
    assert_eq!(SettledRule::said_note(Outcome::Fixed, ""), "fixed");
    assert_eq!(SettledRule::said_note(Outcome::NoCode, ""), "no-code");
    assert_eq!(SettledRule::said_note(Outcome::NoChange, ""), "no-change");
    assert_eq!(SettledRule::said_note(Outcome::NotMine, ""), "not-mine");
    assert_eq!(
        SettledRule::said_note(Outcome::NoChange, "the name is kept"),
        "the name is kept"
    );
}

fn finding(state: Item, about_description: bool, edited_kept: bool) -> SettleItemSnap {
    SettleItemSnap {
        key: "o#1".into(),
        id: "f1".into(),
        kind: "finding".into(),
        state: Some(state),
        word: format!("{state:?}"),
        version: 1,
        about_description,
        edited_kept,
        debate_to_you: None,
        said: String::new(),
        rider: None,
    }
}

#[test]
fn no_code_closes_a_finding_only_about_the_description_and_only_once_it_is_edited() {
    let settle = |snap: &SettleItemSnap| {
        SettledRule::decide_item(snap, Outcome::NoCode, "", "fix-1", None, 100)
    };
    let code = settle(&finding(Item::Open, false, false)).unwrap_err();
    assert!(code.line.contains("is about the code"), "{}", code.line);

    let not_edited = settle(&finding(Item::Open, true, false)).unwrap_err();
    assert!(
        not_edited.line.contains("not edited yet"),
        "{}",
        not_edited.line
    );

    let (edited, _) = settle(&finding(Item::Open, true, true)).unwrap();
    assert_eq!(edited.actions, vec![SettleAction::EditUsed]);
}

#[test]
fn fixed_on_a_finding_already_fixed_locally_moves_it_no_further() {
    let (decision, _) = SettledRule::decide_item(
        &finding(Item::FixedLocally, false, false),
        Outcome::Fixed,
        "",
        "fix-1",
        Some("src/lib.rs:4"),
        100,
    )
    .unwrap();
    assert!(!decision
        .changes
        .iter()
        .any(|change| matches!(change, Change::MoveSession(..))));

    let (open, _) = SettledRule::decide_item(
        &finding(Item::Open, false, false),
        Outcome::Fixed,
        "",
        "fix-1",
        Some("src/lib.rs:4"),
        100,
    )
    .unwrap();
    let events: Vec<&str> = open
        .changes
        .iter()
        .filter_map(|change| match change {
            Change::MoveSession(one, _) => Some(one.event),
            _ => None,
        })
        .collect();
    assert_eq!(
        events,
        vec![ItemEvent::Agree.word(), ItemEvent::Fixed.word()]
    );
}

fn your_call_refusal(kept_reason: &str) -> String {
    let snap = SettleItemSnap {
        said: kept_reason.into(),
        ..finding(Item::YourCall, false, false)
    };
    SettledRule::decide_item(&snap, Outcome::NoChange, "One more try", "fix-1", None, 100)
        .unwrap_err()
        .line
}

#[test]
fn a_finding_that_is_your_call_says_why_it_went_to_you_and_not_the_new_answer() {
    assert_eq!(
        your_call_refusal("3 rounds without agreement"),
        "f1 went to you (3 rounds without agreement): answer it no more, you pick on the card"
    );
}

#[test]
fn a_finding_that_is_your_call_with_no_reason_kept_shows_no_empty_brackets() {
    assert_eq!(
        your_call_refusal(""),
        "f1 went to you: answer it no more, you pick on the card"
    );
}
