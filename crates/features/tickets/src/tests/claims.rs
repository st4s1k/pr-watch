use super::*;

#[test]
fn a_jira_key_is_letters_a_dash_and_digits() {
    assert!(is_key("ABC-5121"));
    assert!(is_key("A1-2"));
    assert!(!is_key("abc-1"));
    assert!(!is_key("ABC-"));
    assert!(!is_key("ABC1"));
    assert!(!is_key("nonsense"));
}
