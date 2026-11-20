use super::names;

#[test]
fn a_key_stands_alone_in_any_case() {
    assert!(names("PRJ-12-void", "PRJ-12"));
    assert!(names("feature/prj-12", "PRJ-12"));
    assert!(!names("PRJ-120-void", "PRJ-12"));
    assert!(!names("XPRJ-12", "PRJ-12"));
    assert!(names("a-PRJ-120-PRJ-12", "PRJ-12"));
}
