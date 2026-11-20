use super::*;

#[test]
fn the_fix_branch_counts_up() {
    assert_eq!(Reopen::next_fix("API-1"), "API-1-fix");
    assert_eq!(Reopen::next_fix("API-1-fix"), "API-1-fix-2");
    assert_eq!(Reopen::next_fix("API-1-fix-2"), "API-1-fix-3");
}
