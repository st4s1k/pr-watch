use super::*;

#[test]
fn matching_version_passes_and_moved_version_is_stale() {
    let kept = Versioned::new(4, "draft");
    kept.check(4).unwrap();
    assert!(matches!(kept.check(5), Err(StoreError::Stale)));
    assert_eq!(kept.into_value(), "draft");
}
