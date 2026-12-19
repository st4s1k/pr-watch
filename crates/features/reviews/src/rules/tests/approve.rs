use super::*;

#[test]
fn refusal_covers_running_head_mismatch_missing_offer_and_changes_standing() {
    let base = ApproveRefusalSnap {
        key: "orders#301".into(),
        head: "a000301".into(),
        running: false,
        offered: Some("a000301".into()),
        dropped: None,
        asks_changes_by_me: false,
    };
    assert_eq!(ApproveRule::refusal(&base), None);

    let running = ApproveRefusalSnap {
        running: true,
        ..base
    };
    assert!(ApproveRule::refusal(&running)
        .unwrap()
        .contains("review is running"));

    let moved = ApproveRefusalSnap {
        key: "orders#301".into(),
        head: "a000999".into(),
        running: false,
        offered: Some("a000301".into()),
        dropped: None,
        asks_changes_by_me: false,
    };
    assert_eq!(
        ApproveRule::refusal(&moved).as_deref(),
        Some("orders#301 was offered for approval at a000301, not a000999: it changed")
    );

    let missing = ApproveRefusalSnap {
        offered: None,
        dropped: None,
        ..moved
    };
    assert!(ApproveRule::refusal(&missing)
        .unwrap()
        .contains("no approval offered"));

    let changes = ApproveRefusalSnap {
        offered: Some("a000999".into()),
        asks_changes_by_me: true,
        ..missing
    };
    assert!(ApproveRule::refusal(&changes)
        .unwrap()
        .contains("your change request stands"));
}

#[test]
fn target_and_land_error_messages() {
    assert_eq!(
        ApproveRule::invalid_pr_message("orders", 301),
        "orders #301 is not a PR of a repo prw watches"
    );
    assert_eq!(
        ApproveRule::land_error_message("denied"),
        "GitHub did not take the approval: denied"
    );
}
