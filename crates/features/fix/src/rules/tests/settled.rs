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
