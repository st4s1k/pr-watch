use prw_core::jirarest::MockJiraRest;
use serde_json::json;

use super::*;

fn rest(updated: &'static str) -> MockJiraRest {
    let mut rest = MockJiraRest::new();
    rest.expect_get().returning(move |path| {
        Ok(if path.ends_with("/myself") {
            json!({"accountId": "me"})
        } else if path.contains("/search/jql") {
            json!({"issues": [{"key": "PRJ-1", "fields": {"updated": updated,
                "summary": "A story", "status": {"name": "In Progress"}}}]})
        } else if path.contains("/changelog") {
            json!({"values": [{"created": "2026-10-29T09:00:00.000+0000",
                "author": {"accountId": "me"},
                "items": [{"field": "status", "fromString": "To Do", "toString": "In Progress"}]}],
                "isLast": true})
        } else {
            json!({"comments": []})
        })
    });
    rest
}

fn report(rest: &MockJiraRest, tickets: &Path, mark: bool) -> String {
    Changes {
        rest,
        tickets,
        keys: vec!["PRJ-1".into(), "PRJ-2".into()],
        mark,
    }
    .report()
    .unwrap()
}

#[test]
fn a_ticket_is_changed_since_its_mark_only_when_jira_updated_it_later() {
    let tickets = std::env::temp_dir().join(format!("prw-changes-{}", std::process::id()));
    let _ = fs::remove_dir_all(&tickets);
    let first = report(&rest("2026-10-28T10:00:00.000+0000"), &tickets, true);
    assert!(
        first.contains("CHANGED since ever (no baseline)"),
        "{first}"
    );
    assert!(
        first.contains("you  status: To Do -> In Progress"),
        "{first}"
    );
    assert!(first.contains("PRJ-2  not found or no access"), "{first}");
    let same = report(&rest("2026-10-28T10:00:00.000+0000"), &tickets, false);
    assert!(
        same.contains("unchanged since 2026-10-28 10:00Z (last --mark)"),
        "{same}"
    );
    let later = report(&rest("2026-10-29T10:00:00.000+0000"), &tickets, false);
    assert!(
        later.contains("CHANGED since 2026-10-28 10:00Z (last --mark)"),
        "{later}"
    );
    let _ = fs::remove_dir_all(tickets);
}
