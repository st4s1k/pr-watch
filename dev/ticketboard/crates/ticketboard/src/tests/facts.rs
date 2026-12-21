use serde_json::json;

use super::*;

#[test]
fn an_issue_reads_its_links_in_jiras_words_and_says_you() {
    let v = json!({"key": "ABC-100", "fields": {"summary": "S", "issuetype": {"name": "Story"},
        "status": {"name": "In Progress"}, "assignee": {"accountId": "me-1", "displayName": "Me"},
        "updated": "2026-10-06T08:00:00.000+0200",
        "issuelinks": [
            {"type": {"outward": "implements", "inward": "is implemented by"}, "outwardIssue": {"key": "XY-17"}},
            {"type": {"outward": "blocks", "inward": "is blocked by"}, "inwardIssue": {"key": "ABC-332"}},
            {"type": {}, "inwardIssue": {"key": "ABC-9"}},
            {"type": {"outward": "relates to"}, "outwardIssue": {"key": "XY-17"}},
            {"type": {"outward": "relates to"}}]}});
    let issue = JiraIssue::of_jira(&v, "me-1");
    assert_eq!(issue.assignee, "you");
    assert_eq!(
        (issue.kind.as_str(), issue.status.as_str()),
        ("Story", "In Progress")
    );
    assert_eq!(issue.links, ["XY-17", "ABC-332", "ABC-9", "XY-17"]);
    let how: Vec<(&str, &str)> = issue
        .how
        .iter()
        .map(|(k, w)| (k.as_str(), w.as_str()))
        .collect();
    assert_eq!(
        how,
        [
            ("ABC-332", "blocked by"),
            ("ABC-9", "linked"),
            ("XY-17", "implements")
        ]
    );
    assert_eq!(JiraIssue::of_jira(&v, "someone").assignee, "Me");
}

#[test]
fn changes_and_comments_come_oldest_first() {
    let page = json!({"isLast": true, "values": [
        {"created": "2026-10-06T09:00:00.000+0000", "author": {"accountId": "a-2", "displayName": "rev.one"},
         "items": [{"field": "status", "fromString": "In Progress", "toString": "In Review"}]},
        {"created": "2026-10-06T10:20:00.000+0000", "author": {"accountId": "a-3", "displayName": "pm.one"},
         "items": [{"field": "assignee", "fromString": "dev.two", "toString": "Me", "to": "me-1"}]}]});
    let comments = json!({"comments": [
        {"id": "7", "created": "2026-10-06T10:10:00.000+0000", "updated": "2026-10-06T09:05:00.000+0000",
         "author": {"accountId": "me-1", "displayName": "Me"},
         "body": {"type": "doc", "content": [{"type": "paragraph", "content": [{"type": "text", "text": "QA passed"}]}]}}]});
    let events = JiraEvent::of_jira(
        &[page],
        &comments,
        "me-1",
        "https://jira.example",
        "ABC-102",
    );
    let said: Vec<(&str, &str, &str, &str)> = events
        .iter()
        .map(|e| {
            (
                e.who.as_str(),
                e.kind.as_str(),
                e.to.as_str(),
                e.what.as_str(),
            )
        })
        .collect();
    assert_eq!(
        said,
        [
            ("rev.one", "change", "In Review", ""),
            ("you", "comment", "", "QA passed"),
            ("pm.one", "change", "you", "")
        ]
    );
    assert_eq!(
        events[1].url,
        "https://jira.example/browse/ABC-102?focusedCommentId=7"
    );
    assert_eq!(events[0].url, "https://jira.example/browse/ABC-102");
}

#[test]
fn only_a_pr_that_names_the_key_in_its_title_or_branch_is_the_tickets() {
    let nodes = json!({"data": {"search": {"nodes": [
        {"number": 41, "url": "https://h/o/r/pull/41", "title": "[ABC-200] Read", "headRefName": "x"},
        {"number": 150, "url": "https://h/o/r/pull/150", "title": "[ABC-99] Column", "headRefName": "feature/ABC-99"},
        {"number": 7, "url": "", "title": "ABC-200", "headRefName": ""}]}}});
    let found: Vec<u64> = GhPr::naming(&nodes, "ABC-200")
        .expect("an answer")
        .iter()
        .map(|p| p.number)
        .collect();
    assert_eq!(found, [41]);
    assert!(GhPr::naming(&json!({"errors": []}), "ABC-200").is_none());
    assert!(GhPr::naming(&json!({"data": null}), "ABC-200").is_none());
}

#[test]
fn a_pr_keeps_the_number_gh_gives_it() {
    let pr = GhPr::from_json(&json!({"number": 7, "state": "OPEN",
        "url": "https://github.example/acme/acme-invoices/pull/9", "headRefName": "feature/ABC-200"}));
    assert_eq!(pr.number, 7);
}
