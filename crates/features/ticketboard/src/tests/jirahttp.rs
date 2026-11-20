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
    let issue = issue_of(&v, "me-1");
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
    ); // the first words kept
    assert_eq!(issue_of(&v, "someone").assignee, "Me");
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
    let events = events_of(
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
fn a_jira_failure_says_the_cards_words() {
    let failed = |line: &str| Fail::Failed {
        status: Some(500),
        line: line.into(),
    };
    assert_eq!(
        call_why(&failed("HTTP 500")),
        "Jira did not answer (HTTP 500). The board asks again in 2 minutes."
    );
    let long = call_why(&failed(&"x".repeat(300)));
    assert_eq!(
        long,
        format!(
            "Jira did not answer ({}). The board asks again in 2 minutes.",
            "x".repeat(100)
        )
    );
    let no_site = Fail::NoLogin("no Jira site: set jira_site, then run prw jira login".into());
    assert_eq!(
        open_why(&no_site),
        "no Jira site: set jira_site, then run prw jira login"
    );
    assert!(
        open_why(&Fail::Refused("HTTP 401".into())).starts_with("Jira did not answer (HTTP 401)")
    );
}

#[test]
fn a_search_answer_gives_the_times() {
    let found = json!({"issues": [{"key": "ABC-1", "fields": {"updated": "t1"}}, {"key": "ABC-2", "fields": {}}]});
    assert_eq!(
        stamps_of_search(&found).get("ABC-1").map(String::as_str),
        Some("t1")
    );
    assert_eq!(
        stamps_of_search(&found).get("ABC-2").map(String::as_str),
        Some("")
    );
}

/// A reader on a fake Jira, its login made by hand.
fn real_on(jira: &testkit::FakeJira) -> Real {
    let real = Real::open(&prw_core::statedir::StateDir::new(".")).expect("a reader");
    let login = prw_core::jira::Login {
        email: "me@example.com".into(),
        token: "t".into(),
    };
    let opened = Jira::with(&jira.url, login).map_err(|f| open_why(&f));
    assert!(real.jira.set(opened).is_ok());
    real
}

#[test]
fn the_probe_never_reads_the_cache_nor_writes_one() {
    let search = |stamp: &str| {
        json!({"issues": [{"key": "PROBECACHE-1", "fields": {"updated": stamp}}]}).to_string()
    };
    let jira = testkit::FakeJira::start(&[("POST /rest/api/3/search/jql", &search("new"))]);
    let keys = vec!["PROBECACHE-1".to_string()];
    let body = json!({"jql": "key in (PROBECACHE-1) OR parent = PROBECACHE-0", "fields": ["updated"], "maxResults": 100});
    let name = json!(["jira", &body]).to_string();
    // an old answer kept under the name the cache would use
    let stale = json!({"issues": [{"key": "PROBECACHE-1", "fields": {"updated": "old"}}]});
    real_on(&jira).fresh().cached(&name, 120, || Some(stale));

    let real = real_on(&jira);
    for _ in 0..2 {
        let stamps = real.probe(&keys, "PROBECACHE-0").expect("stamps");
        assert_eq!(stamps.get("PROBECACHE-1").map(String::as_str), Some("new")); // not the kept "old"
    }
    assert_eq!(jira.seen().len(), 2); // Jira was asked both times
    let kept = real.cached(&name, 120, || None).expect("the old one is still there");
    assert_eq!(kept["issues"][0]["fields"]["updated"], "old"); // the probe wrote nothing
}
