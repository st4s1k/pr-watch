use super::*;

fn story(id: &str) -> Record {
    Record {
        id: id.into(),
        kind: Kind::Build,
        key: "API-8122".into(),
        folder: "/s/checkouts/tickets/storage-API-8122".into(),
        ..Record::default()
    }
}

#[test]
fn a_second_story_session_is_named_by_its_repo_from_its_record() {
    assert_eq!(
        Member::role_of(&story("API-8122-storage-build"), 2),
        "story@storage"
    );
    assert_eq!(
        Member::role_of(&story("plan-API-8122-storage"), 2),
        "story@storage"
    );
}

#[test]
fn the_first_story_session_is_the_story() {
    assert_eq!(
        Member::role_of(&story("API-8122-storage-build"), 1),
        "story"
    );
}
