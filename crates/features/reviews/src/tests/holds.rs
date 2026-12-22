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
fn a_reason_is_kept_as_the_word_it_is_shown_with() {
    let kept = [
        (Reason::Plan, "plan"),
        (Reason::Usage, "usage"),
        (Reason::Hours, "hours"),
        (Reason::Limit, "limit"),
        (Reason::Quiet, "quiet"),
        (Reason::Pause, "pause"),
        (Reason::Network, "network"),
    ];
    for (reason, word) in kept {
        assert_eq!(reason.word(), word);
        assert_eq!(json!(reason), json!(word));
        assert_eq!(
            serde_json::from_value::<Reason>(json!(word)).ok(),
            Some(reason)
        );
    }
}
