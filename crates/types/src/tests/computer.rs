#[cfg(any(target_os = "macos", target_os = "linux"))]
use super::*;

#[test]
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn the_ancestors_start_with_the_parent_and_go_further_up() {
    let found = Computer::ancestors(std::process::id());
    assert_eq!(found.first(), Some(&std::os::unix::process::parent_id()));
    assert!(found.len() > 1, "{found:?}");
}
