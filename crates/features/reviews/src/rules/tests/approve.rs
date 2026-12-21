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

#[test]
fn an_offer_dropped_at_this_head_still_allows_the_approval() {
    let dropped_here = ApproveRefusalSnap {
        key: "orders#301".into(),
        head: "a000301".into(),
        running: false,
        offered: None,
        dropped: Some("a000301".into()),
        asks_changes_by_me: false,
    };
    assert_eq!(ApproveRule::refusal(&dropped_here), None);

    let dropped_before = ApproveRefusalSnap {
        dropped: Some("a000200".into()),
        ..dropped_here
    };
    assert!(ApproveRule::refusal(&dropped_before)
        .unwrap()
        .contains("no approval offered"));
}

#[test]
fn after_github_took_it_a_running_review_no_longer_refuses() {
    let taken = ApproveRefusalSnap {
        key: "orders#301".into(),
        head: "a000301".into(),
        running: true,
        offered: Some("a000301".into()),
        dropped: None,
        asks_changes_by_me: false,
    };
    assert_eq!(ApproveRule::refusal_once_taken(&taken), None);

    let moved = ApproveRefusalSnap {
        offered: Some("a000999".into()),
        ..taken
    };
    assert_eq!(
        ApproveRule::refusal_once_taken(&moved).as_deref(),
        Some("orders#301 was offered for approval at a000999, not a000301: it changed")
    );

    let missing = ApproveRefusalSnap {
        offered: None,
        ..moved
    };
    assert_eq!(
        ApproveRule::refusal_once_taken(&missing).as_deref(),
        Some("orders#301 has no approval offered: no pass found it ready")
    );

    let changes = ApproveRefusalSnap {
        offered: Some("a000301".into()),
        asks_changes_by_me: true,
        ..missing
    };
    assert_eq!(
        ApproveRule::refusal_once_taken(&changes).as_deref(),
        Some(
            "orders#301: your change request stands on it; an approval would lift it: not approved"
        )
    );
}
