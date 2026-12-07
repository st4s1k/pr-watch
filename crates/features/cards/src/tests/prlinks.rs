use std::path::Path;

use prw_store::store;
use serde_json::json;

use super::{Link, PrLinks, SprintPick};

#[test]
fn the_sprint_is_the_active_one_else_the_last_closed() {
    let active =
        json!({"id": 23, "name": "Sprint 23", "state": "active", "end": "2026-11-25T00:00:00Z"});
    let future =
        json!({"id": 24, "name": "Sprint 24", "state": "future", "start": "2026-11-26T00:00:00Z"});
    let past =
        json!({"id": 22, "name": "Sprint 22", "state": "closed", "end": "2026-11-11T00:00:00Z"});

    assert_eq!(
        SprintPick::of(&json!({"sprint": active, "past": past})),
        Some(active.clone())
    );
    assert_eq!(
        SprintPick::of(&json!({"sprint": future, "past": past})),
        Some(past.clone())
    );
    assert_eq!(
        SprintPick::of(&json!({"sprint": null, "past": past})),
        Some(past)
    );
    assert_eq!(
        SprintPick::of(&json!({"sprint": future, "past": null})),
        None
    );
    assert_eq!(SprintPick::of(&json!({})), None);
}

#[test]
fn a_line_is_written_once_and_a_blank_sprint_is_filled_later() {
    let conn = store::open(Path::new(":memory:")).unwrap();
    let links = PrLinks(&conn);

    let first = Link {
        pr: "acme/harbor#214".into(),
        ticket: "KIT-143".into(),
        story: String::new(),
        sprint: String::new(),
    };
    links.put(&first).unwrap();
    assert_eq!(links.get("acme/harbor#214").unwrap(), Some(first.clone()));

    links
        .put(&Link {
            pr: "acme/harbor#214".into(),
            ticket: "KIT-999".into(),
            story: "KIT-900".into(),
            sprint: r#"{"id":99}"#.into(),
        })
        .unwrap();
    assert_eq!(
        links.get("acme/harbor#214").unwrap(),
        Some(first),
        "INSERT OR IGNORE keeps the first line"
    );

    links
        .fill("acme/harbor#214", "KIT-140", r#"{"id":23}"#)
        .unwrap();
    assert_eq!(
        links.get("acme/harbor#214").unwrap(),
        Some(Link {
            pr: "acme/harbor#214".into(),
            ticket: "KIT-143".into(),
            story: "KIT-140".into(),
            sprint: r#"{"id":23}"#.into(),
        })
    );

    links
        .fill("acme/harbor#214", "KIT-888", r#"{"id":24}"#)
        .unwrap();
    assert_eq!(
        links.get("acme/harbor#214").unwrap().unwrap().sprint,
        r#"{"id":23}"#,
        "fill never overwrites a non-blank sprint"
    );
}
