use prw_types::{CommitSha, PrNumber};

use crate::rules::retarget::RetargetRule;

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

#[test]
fn squashed_pick_skips_own_and_already_in_main() {
    let h1: CommitSha = "1111111".parse().unwrap();
    let h2: CommitSha = "2222222".parse().unwrap();
    let h3: CommitSha = "3333333".parse().unwrap();
    let merged = vec![
        (PrNumber::new(2), h1.clone()),
        (PrNumber::new(3), h2.clone()),
        (PrNumber::new(4), h3.clone()),
    ];
    let picked = RetargetRule::squashed_pick(
        &merged,
        PrNumber::new(2),
        "main",
        |sha| *sha == h1 || *sha == h2 || *sha == h3,
        |sha| *sha == h2,
    )
    .unwrap();
    assert_eq!(picked.number, PrNumber::new(4));
    assert_eq!(picked.head, h3);
    assert_eq!(
        RetargetRule::squash_seen_key("3333333", Some(&h2)),
        "3333333 2222222"
    );
    assert_eq!(RetargetRule::squash_seen_key("3333333", None), "3333333 ");
}
