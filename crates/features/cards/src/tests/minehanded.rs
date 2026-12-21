use serde_json::json;

use super::HandedBody;

#[test]
fn a_windows_conflict_file_path_keeps_only_its_file_name() {
    let pr = json!({
        "ticketClaim": false,
        "handed": [{
            "id": "1",
            "what": r"Stopped. It conflicts in C:\work\orders\src\a.rs.",
            "by": "me",
            "at": "2026-12-20T10:00:00Z"
        }]
    });
    let body = HandedBody::json(&pr, "1", 1_700_000_000);
    assert_eq!(body["files"][0]["name"], "a.rs");
    assert_eq!(body["files"][0]["path"], r"C:\work\orders\src\a.rs");
}
