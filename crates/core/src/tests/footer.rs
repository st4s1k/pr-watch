use super::*;

#[test]
fn one_footer_however_often_it_is_added() {
    let once = Footer::Inline.add("Rename this.");
    assert_eq!(Footer::Inline.add(&once), once);
    assert_eq!(Footer::Short.add(&once).matches("🤖").count(), 1);
    assert_eq!(Footer::Short.add(""), Footer::Short.text());
}
