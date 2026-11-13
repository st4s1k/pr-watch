use super::*;

#[test]
fn one_footer_however_often_it_is_added() {
    let once = add("Rename this.", INLINE);
    assert_eq!(add(&once, INLINE), once);
    assert_eq!(add(&once, SHORT).matches("🤖").count(), 1);
    assert!(add("", SHORT) == SHORT);
}
