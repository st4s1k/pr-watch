use super::*;

fn story(id: &str) -> Record {
    Record {
        id: id.into(),
        kind: Kind::Build,
        key: "PRJ-2121".into(),
        folder: "/s/checkouts/tickets/trading-PRJ-2121".into(),
        ..Record::default()
    }
}

#[test]
fn a_second_story_session_is_named_by_its_repo_from_its_record() {
    assert_eq!(
        Member::role_of(&story("PRJ-2121-trading-build"), 2),
        "story@trading"
    );
    assert_eq!(
        Member::role_of(&story("plan-PRJ-2121-trading"), 2),
        "story@trading"
    );
}

#[test]
fn the_first_story_session_is_the_story() {
    assert_eq!(
        Member::role_of(&story("PRJ-2121-trading-build"), 1),
        "story"
    );
}
