use super::*;

fn hold(reason: &str, until: Option<i64>) -> Hold {
    Hold {
        reason: reason.into(),
        since: 0,
        until,
        limit: None,
    }
}

#[test]
fn the_hold_that_ends_last_wins() {
    let holds = [hold("limit", Some(100)), hold("hours", Some(900))];
    assert_eq!(Hold::latest(&holds).unwrap().reason, "hours");
    let holds = [hold("hours", Some(900)), hold("pause", None)];
    assert_eq!(Hold::latest(&holds).unwrap().reason, "pause");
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
