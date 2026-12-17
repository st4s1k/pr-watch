use super::*;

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
