use super::names;

#[test]
fn a_key_stands_alone_in_any_case() {
    assert!(names("API-12-void", "API-12"));
    assert!(names("feature/api-12", "API-12"));
    assert!(!names("API-120-void", "API-12"));
    assert!(!names("XSBK-12", "API-12"));
    assert!(names("a-API-120-API-12", "API-12"));
}
