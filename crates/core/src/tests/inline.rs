use serde_json::json;

use super::{inline, Inline};

#[test]
fn criterion_with_backticks_gives_three_pieces() {
    let pieces = inline("A event with ce_type `a-b.v1` adds it");
    assert_eq!(
        pieces,
        vec![
            json!({"kind": "text", "text": "A event with ce_type "}),
            json!({"kind": "code", "text": "a-b.v1"}),
            json!({"kind": "text", "text": " adds it"}),
        ]
    );
    assert_eq!(Inline::pieces("plain `x`"), inline("plain `x`"));
}
