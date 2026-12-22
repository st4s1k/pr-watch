use super::*;

fn hold(reason: Reason, until: Option<i64>) -> Hold {
    Hold {
        reason,
        since: 0,
        until,
        limit: None,
    }
}

#[test]
fn the_hold_that_ends_last_wins() {
    let holds = [
        hold(Reason::Limit, Some(100)),
        hold(Reason::Hours, Some(900)),
    ];
    assert_eq!(Hold::latest(&holds).unwrap().reason, Reason::Hours);
    let holds = [hold(Reason::Hours, Some(900)), hold(Reason::Pause, None)];
    assert_eq!(Hold::latest(&holds).unwrap().reason, Reason::Pause);
    assert!(Hold::latest(&[]).is_none());
}

#[test]
fn a_second_word_of_the_same_person_leaves_the_first_look_signature_alone() {
    let said = |at: &str| prw_pr::picture::Said {
        by: "eve".into(),
        at: at.into(),
        ..Default::default()
    };
    let mut picture = prw_pr::picture::Picture {
        said: vec![said("2026-11-02T10:00:00Z")],
        ..Default::default()
    };
    let before = crate::firstlook::FirstLook::signature(&picture);
    picture.said.push(said("2026-11-02T10:05:00Z"));
    assert_eq!(crate::firstlook::FirstLook::signature(&picture), before);
}

#[test]
fn a_hold_of_each_reason_reads_and_writes_the_text_already_stored() {
    let stored = [
        (Reason::Plan, r#"{"reason":"plan","since":0,"until":900}"#),
        (Reason::Usage, r#"{"reason":"usage","since":0,"until":900}"#),
        (Reason::Hours, r#"{"reason":"hours","since":0,"until":900}"#),
        (Reason::Limit, r#"{"reason":"limit","since":0,"until":900}"#),
        (Reason::Quiet, r#"{"reason":"quiet","since":0,"until":900}"#),
        (Reason::Pause, r#"{"reason":"pause","since":0,"until":900}"#),
        (
            Reason::Network,
            r#"{"reason":"network","since":0,"until":900}"#,
        ),
    ];
    for (reason, text) in stored {
        let hold = hold(reason, Some(900));
        assert_eq!(serde_json::to_string(&hold).unwrap(), text);
        assert_eq!(serde_json::from_str::<Hold>(text).unwrap(), hold);
    }
    let unknown = r#"{"reason":"weather","since":0,"until":900}"#;
    assert!(serde_json::from_str::<Hold>(unknown).is_err());
}

#[test]
fn a_card_names_each_reason_with_its_stored_word() {
    let words = [
        (Reason::Plan, "plan"),
        (Reason::Usage, "usage"),
        (Reason::Hours, "hours"),
        (Reason::Limit, "limit"),
        (Reason::Quiet, "quiet"),
        (Reason::Pause, "pause"),
        (Reason::Network, "network"),
    ];
    for (reason, word) in words {
        assert_eq!(hold(reason, None).json()["reason"], word);
    }
}
