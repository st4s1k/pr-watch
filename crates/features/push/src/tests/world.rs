use super::*;

fn session(kind: Kind, key: &str, pr: &str) -> Record {
    Record {
        kind,
        key: key.into(),
        pr: pr.into(),
        ..Record::default()
    }
}

#[test]
fn a_build_session_started_with_no_pr_is_the_owner_through_its_ticket() {
    let tickets = vec!["ORD-7".to_string()];
    let build = session(Kind::Build, "ORD-7", "");
    assert!(WorldOf::works(&build, Some(Kind::Build), "o#1", &tickets));
    let other = session(Kind::Build, "ORD-9", "");
    assert!(!WorldOf::works(&other, Some(Kind::Build), "o#1", &tickets));
}

#[test]
fn a_build_session_that_began_before_the_stay_still_began_but_a_fix_session_must_begin_in_it() {
    let build = Record {
        began: 10,
        ..session(Kind::Build, "ORD-7", "")
    };
    assert!(WorldOf::began_for(&build, 50));
    let fix = Record {
        began: 10,
        ..session(Kind::Fix, "", "o#1")
    };
    assert!(!WorldOf::began_for(&fix, 50));
    assert!(WorldOf::began_for(&fix, 5));
}

#[test]
fn the_other_owners_are_found_by_their_pr() {
    let fix = session(Kind::Fix, "", "o#1");
    assert!(WorldOf::works(&fix, Some(Kind::Fix), "o#1", &[]));
    assert!(!WorldOf::works(&fix, Some(Kind::Fix), "o#2", &[]));
    assert!(!WorldOf::works(&fix, None, "o#1", &[]));
}
