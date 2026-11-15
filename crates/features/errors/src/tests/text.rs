use super::*;

#[test]
fn secrets_are_blanked_wherever_they_sit() {
    let token = "ghp_abcdefghijklmnopqrstuvwx";
    for text in [
        format!("the token {token} was refused"),
        "Authorization: token abcd1234".to_string(),
        "Authorization: Bearer abcdefghijklmnop".to_string(),
        "clone https://me:hunter2@host.test/repo".to_string(),
        "GET /x?access_token=abc123&page=2".to_string(),
        "GH_TOKEN=abc123".to_string(),
        r#"{"password": "abc123"}"#.to_string(),
    ] {
        let said = Message(&text).redacted();
        assert!(said.contains(BLANK), "{text} -> {said}");
        for secret in [token, "abcd1234", "hunter2", "abc123", "abcdefghijklmnop"] {
            assert!(!said.contains(secret), "{text} -> {said}");
        }
    }
    assert_eq!(
        Message("the push of orders failed").redacted(),
        "the push of orders failed"
    );
}

#[test]
fn two_occurrences_of_one_error_share_a_key() {
    let one = Message("push of orders #167 failed: HTTP 403 at 2026-11-02T10:00:00Z")
        .key("pushes", Some("orders"));
    let two = Message("push of orders #168 failed: HTTP 403 at 2026-11-03T11:30:00Z")
        .key("pushes", Some("orders"));
    assert_eq!(one, two);
    assert_ne!(
        one,
        Message("push of orders #168 failed: HTTP 500").key("pushes", Some("orders"))
    );
    assert_ne!(
        one,
        Message("push of orders #167 failed: HTTP 403").key("pushes", Some("billing"))
    );
}
