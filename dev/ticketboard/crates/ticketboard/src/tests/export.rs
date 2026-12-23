use super::*;
use crate::fakejira::{FakeJira, STORY_ROUTE, STORY_XML, SUB_ROUTE, SUB_XML};
use crate::jiraapi::Login;
use crate::temp::Temp;
use std::fs;

fn jira_at(fake: &FakeJira) -> Jira {
    let login = Login {
        email: "me@example.com".into(),
        token: "t".into(),
    };
    Jira::with(&fake.url, login).expect("a client")
}

#[test]
fn a_changed_ticket_is_saved_again_in_the_boards_own_folder() {
    let folder = Temp::new();
    folder.put("ABC-100.xml", "<item>old</item>");
    let fake = FakeJira::start(&[(STORY_ROUTE, STORY_XML), (SUB_ROUTE, SUB_XML)]);
    let saved = Export::save(&jira_at(&fake), &folder.0, "ABC-100").expect("saved");
    assert_eq!(saved, ["ABC-100", "ABC-101"]);
    assert_eq!(folder.text("ABC-100.xml").as_deref(), Some(STORY_XML));
    assert_eq!(folder.text("ABC-101.xml").as_deref(), Some(SUB_XML));
    let left = fs::read_dir(&folder.0).expect("a folder").count();
    assert_eq!(left, 2, "no temp file is left");
}

#[test]
fn an_answer_that_is_not_the_tickets_xml_saves_nothing() {
    let folder = Temp::new();
    folder.put("ABC-100.xml", "<item>old</item>");
    let page = "<html><body>Log in to continue</body></html>";
    let fake = FakeJira::start(&[(STORY_ROUTE, page)]);
    let said = Export::save(&jira_at(&fake), &folder.0, "ABC-100").expect_err("not saved");
    assert!(matches!(said, Error::NotIssueXml { .. }), "{said}");
    assert!(said.to_string().contains("ABC-100"));
    assert_eq!(
        folder.text("ABC-100.xml").as_deref(),
        Some("<item>old</item>")
    );
    assert_eq!(folder.text("ABC-101.xml"), None);
}

#[test]
fn a_subtask_that_cannot_be_fetched_saves_nothing() {
    let folder = Temp::new();
    folder.put("ABC-100.xml", "<item>old</item>");
    let fake = FakeJira::start(&[(STORY_ROUTE, STORY_XML)]);
    Export::save(&jira_at(&fake), &folder.0, "ABC-100").expect_err("not saved");
    assert_eq!(
        folder.text("ABC-100.xml").as_deref(),
        Some("<item>old</item>")
    );
    assert_eq!(folder.text("ABC-101.xml"), None);
    let left = fs::read_dir(&folder.0).expect("a folder").count();
    assert_eq!(left, 1, "no temp file is left");
}

#[test]
fn a_subtask_answer_that_is_not_its_xml_saves_nothing() {
    let folder = Temp::new();
    folder.put("ABC-100.xml", "<item>old</item>");
    let page = "<html><body>Log in to continue</body></html>";
    let fake = FakeJira::start(&[(STORY_ROUTE, STORY_XML), (SUB_ROUTE, page)]);
    let said = Export::save(&jira_at(&fake), &folder.0, "ABC-100").expect_err("not saved");
    assert!(matches!(said, Error::NotIssueXml { .. }), "{said}");
    assert!(said.to_string().contains("ABC-101"));
    assert_eq!(
        folder.text("ABC-100.xml").as_deref(),
        Some("<item>old</item>")
    );
    assert_eq!(folder.text("ABC-101.xml"), None);
    let left = fs::read_dir(&folder.0).expect("a folder").count();
    assert_eq!(left, 1, "no temp file is left");
}
