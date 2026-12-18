use super::*;

#[test]
fn the_reason_is_the_why_before_the_facts_the_read_found() {
    assert_eq!(reason("A refused; the read found: B"), "A refused");
    assert_eq!(reason("A whole why"), "A whole why");
    assert_eq!(reason(""), "");
}
