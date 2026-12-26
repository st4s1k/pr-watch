use serde_json::json;

use crate::jira::confluence::{fallback_name, is_url, parse_address, parse_page_json, PageAddress};

#[test]
fn parses_space_pages_address_with_and_without_slug() {
    assert_eq!(
        parse_address(
            "https://acme.atlassian.net/wiki/spaces/ENG/pages/123456/Architecture+Decisions"
        ),
        Ok(PageAddress {
            site: "https://acme.atlassian.net".into(),
            id: "123456".into(),
        })
    );
    assert_eq!(
        parse_address("https://acme.atlassian.net/wiki/spaces/ENG/pages/987654?atlOrigin=abc#sec"),
        Ok(PageAddress {
            site: "https://acme.atlassian.net".into(),
            id: "987654".into(),
        })
    );
}

#[test]
fn parses_edit_and_viewpage_addresses() {
    assert_eq!(
        parse_address("https://acme.atlassian.net/wiki/spaces/ENG/pages/edit-v2/445566"),
        Ok(PageAddress {
            site: "https://acme.atlassian.net".into(),
            id: "445566".into(),
        })
    );
    assert_eq!(
        parse_address("https://acme.atlassian.net/wiki/pages/viewpage.action?pageId=778899"),
        Ok(PageAddress {
            site: "https://acme.atlassian.net".into(),
            id: "778899".into(),
        })
    );
}

#[test]
fn rejects_non_wiki_or_missing_page_id_addresses() {
    assert!(parse_address("https://acme.atlassian.net/browse/PRJ-1")
        .unwrap_err()
        .to_string()
        .contains("/wiki/"));
    assert!(
        parse_address("https://acme.atlassian.net/wiki/spaces/ENG/overview")
            .unwrap_err()
            .to_string()
            .contains("page id")
    );
    assert!(is_url("https://acme.atlassian.net/wiki/spaces/ENG/pages/1"));
    assert!(!is_url("~/work/decisions"));
}

#[test]
fn fallback_name_reads_slug_or_page_id() {
    assert_eq!(
        fallback_name(
            "https://acme.atlassian.net/wiki/spaces/ENG/pages/123456/Architecture+Decisions"
        ),
        "Architecture Decisions"
    );
    assert_eq!(
        fallback_name("https://acme.atlassian.net/wiki/spaces/ENG/pages/123456"),
        "page-123456"
    );
}

#[test]
fn parses_v2_page_json_with_adf_string_into_plain_text() {
    let adf_doc = json!({
        "type": "doc",
        "version": 1,
        "content": [
            {
                "type": "heading",
                "attrs": {"level": 1},
                "content": [{"type": "text", "text": "Rules"}]
            },
            {
                "type": "paragraph",
                "content": [{"type": "text", "text": "Keep payloads small."}]
            }
        ]
    });
    let body = json!({
        "id": "123456",
        "title": "Architecture decisions",
        "version": {
            "number": 12,
            "createdAt": "2026-11-03T10:20:30.000Z"
        },
        "body": {
            "atlas_doc_format": {
                "representation": "atlas_doc_format",
                "value": adf_doc.to_string()
            }
        }
    });
    let page = parse_page_json(&body).expect("parsed");
    assert_eq!(page.id, "123456");
    assert_eq!(page.title, "Architecture decisions");
    assert_eq!(page.version, 12);
    assert_eq!(page.updated, "2026-11-03");
    assert_eq!(page.text, "Rules\nKeep payloads small.\n");
}

#[test]
fn a_date_with_a_letter_of_two_bytes_at_its_tenth_byte_is_read() {
    let page = parse_page_json(&json!({
        "id": "1",
        "title": "T",
        "version": {"number": 3, "createdAt": "&amp;****\u{e9}"},
        "body": {"atlas_doc_format": {"value": ""}},
    }))
    .unwrap();
    assert_eq!(page.updated, "&amp;****\u{e9}");
}

#[test]
fn parse_page_json_rejects_traversal_page_ids() {
    for bad in ["../../etc/passwd", "..", ".", "/abs", "a/b", "a\\b", "1\0x"] {
        let body = json!({
            "id": bad,
            "title": "T",
            "version": {"number": 1},
            "body": {"atlas_doc_format": {"value": ""}},
        });
        assert!(parse_page_json(&body).is_err(), "{bad}");
    }
}
