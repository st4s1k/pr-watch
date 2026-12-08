use std::path::Path;

use prw_store::claimed::Claims;
use prw_store::store;
use serde_json::json;

use super::HistoryLink;
use crate::prlinks::{Link, PrLinks};

#[test]
fn every_found_pr_is_linked_from_the_search() {
    let conn = store::open(Path::new(":memory:")).unwrap();
    let sprint =
        json!({"id": 23, "name": "Sprint 23", "state": "active", "end": "2026-11-25T00:00:00Z"});
    Claims(&conn)
        .keep_read(&json!({
            "rows": [{
                "key": "KIT-143",
                "subtask": true,
                "parent": {"key": "KIT-140", "title": "Export job retries"},
                "sprint": sprint,
            }]
        }))
        .unwrap();
    let found = json!({
        "at": {"github.com": "2026-11-16T12:00:00Z"},
        "prs": [
            {"key": "acme/harbor#214", "host": "github.com", "title": "Add retry", "ticket": "KIT-143"},
            {"key": "acme/harbor#215", "host": "github.com", "title": "Tidy", "ticket": "KIT-150"},
        ]
    });

    HistoryLink { conn: &conn }.run(&found).unwrap();

    assert_eq!(
        PrLinks(&conn).all().unwrap(),
        vec![
            Link {
                pr: "acme/harbor#214".into(),
                ticket: "KIT-143".into(),
                story: "KIT-140".into(),
                sprint: sprint.to_string(),
            },
            Link {
                pr: "acme/harbor#215".into(),
                ticket: "KIT-150".into(),
                story: String::new(),
                sprint: String::new(),
            },
        ]
    );
}
