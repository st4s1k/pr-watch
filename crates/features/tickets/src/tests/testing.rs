use super::*;

#[test]
fn a_status_is_testing_by_its_words_or_by_settings() {
    let extra = vec!["Verify".to_string()];
    for yes in ["In Testing", "Ready for QA", "QA", "verify", " Verify "] {
        assert!(Testing(extra.clone()).named(yes), "{yes}");
    }
    for no in ["", "In Progress", "Aqaba", "Done"] {
        assert!(!Testing(extra.clone()).named(no), "{no}");
    }
}

#[test]
fn the_search_adds_the_testing_statuses_quoted() {
    assert_eq!(
        Testing(vec![]).jql(),
        "assignee = currentUser() ORDER BY Rank ASC"
    );
    assert_eq!(
            Testing(vec!["In Testing".into(), "Say \"hi\"".into()]).jql(),
            "assignee = currentUser() OR (assignee was currentUser() AND status in (\"In Testing\", \"Say \\\"hi\\\"\")) ORDER BY Rank ASC"
        );
}
