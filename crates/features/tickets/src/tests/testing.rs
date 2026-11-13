use super::*;

#[test]
fn a_status_is_testing_by_its_words_or_by_settings() {
    let extra = vec!["Verify".to_string()];
    for yes in ["In Testing", "Ready for QA", "QA", "verify", " Verify "] {
        assert!(named(yes, &extra), "{yes}");
    }
    for no in ["", "In Progress", "Aqaba", "Done"] {
        assert!(!named(no, &extra), "{no}");
    }
}

#[test]
fn the_search_adds_the_testing_statuses_quoted() {
    assert_eq!(jql(&[]), "assignee = currentUser() ORDER BY Rank ASC");
    assert_eq!(
            jql(&["In Testing".into(), "Say \"hi\"".into()]),
            "assignee = currentUser() OR (assignee was currentUser() AND status in (\"In Testing\", \"Say \\\"hi\\\"\")) ORDER BY Rank ASC"
        );
}
