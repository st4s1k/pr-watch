use super::*;

#[test]
fn the_fix_branch_counts_up() {
    assert_eq!(Reopen::next_fix("PRJ-1"), "PRJ-1-fix");
    assert_eq!(Reopen::next_fix("PRJ-1-fix"), "PRJ-1-fix-2");
    assert_eq!(Reopen::next_fix("PRJ-1-fix-2"), "PRJ-1-fix-3");
}
