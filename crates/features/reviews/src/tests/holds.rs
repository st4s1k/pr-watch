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
