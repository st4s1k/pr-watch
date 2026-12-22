use prw_types::{CommitSha, PrNumber};

use crate::rules::retarget::{MergedPr, RetargetRule};

#[test]
fn stranded_and_login_checks() {
    assert!(!RetargetRule::should_check_stranded("", "main"));
    assert!(!RetargetRule::should_check_stranded("main", "main"));
    assert!(RetargetRule::should_check_stranded("ORD-1-parent", "main"));

    assert!(
        RetargetRule::decide_stranded_merged("orders#2", "ORD-1", PrNumber::new(1), false).is_err()
    );
    assert!(
        RetargetRule::decide_stranded_merged("orders#2", "ORD-1", PrNumber::new(1), true).is_ok()
    );
}

fn merged(number: u64, last_head: &str, old_heads: &[&str]) -> MergedPr {
    MergedPr {
        number: PrNumber::new(number),
        last_head: last_head.parse().unwrap(),
        old_heads: old_heads.iter().map(ToString::to_string).collect(),
    }
}

fn picked(merged: &[MergedPr], not_in_main: &[&str]) -> Option<(u64, String)> {
    let not_in_main: Vec<CommitSha> = not_in_main.iter().map(|sha| sha.parse().unwrap()).collect();
    RetargetRule::squashed_pick(merged, PrNumber::new(2), &not_in_main)
        .map(|pick| (pick.merged.number.get(), pick.stands_on.to_string()))
}

#[test]
fn squashed_pick_skips_own_and_already_in_main() {
    let listed = [
        merged(2, "1111111", &[]),
        merged(3, "2222222", &[]),
        merged(4, "3333333", &[]),
    ];
    assert_eq!(
        picked(&listed, &["1111111", "3333333"]),
        Some((4, "3333333".into()))
    );
}

#[test]
fn squashed_pick_takes_no_old_head_that_is_in_main_already() {
    let listed = [merged(3, "2222222", &["1111111"])];
    assert_eq!(picked(&listed, &["5555555"]), None);
    assert_eq!(
        picked(&listed, &["5555555", "1111111"]),
        Some((3, "1111111".into()))
    );
}

#[test]
fn squashed_pick_takes_the_merged_pr_right_below_not_one_further_down() {
    let listed = [
        merged(3, "2222222", &["1111111"]),
        merged(4, "3333333", &[]),
    ];
    assert_eq!(
        picked(&listed, &["5555555", "3333333", "1111111"]),
        Some((4, "3333333".into()))
    );
}

#[test]
fn a_look_that_found_nothing_is_kept_for_one_pair_of_heads() {
    let main: CommitSha = "2222222".parse().unwrap();
    let seen = RetargetRule::squash_seen_key("3333333", Some(&main));
    assert_eq!(seen, "last and old heads in 3333333 over 2222222");
    assert_ne!(seen, RetargetRule::squash_seen_key("3333333", None));
}
