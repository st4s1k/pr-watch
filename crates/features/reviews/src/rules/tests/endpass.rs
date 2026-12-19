use prw_pr::readat::ReadAt;

use super::*;

#[test]
fn end_ready_head_pinning_and_validation() {
    let local = EndLocalSnap {
        claim_head: "aaaa111".into(),
        plan_empty: false,
        level_refusal: None,
    };
    let good_local = ReadAt::of("aaaa111".parse().ok(), 1, local).unwrap();
    assert!(EndPassRule::check_local_ready(&good_local, "orders#1").is_ok());

    let wrong_head = ReadAt::of("bbbb222".parse().ok(), 1, good_local.value).unwrap();
    let err = EndPassRule::check_local_ready(&wrong_head, "orders#1").unwrap_err();
    assert!(err.line.contains("--head aaaa111"), "{}", err.line);

    let host = EndHostSnap {
        verdict: "approve".into(),
        note: None,
        threads: Vec::new(),
        to_default: true,
        me: "me".into(),
    };
    let good_host = ReadAt::of("aaaa111".parse().ok(), 1, host).unwrap();
    assert!(EndPassRule::check_host_ready(&good_host, "orders#1").is_ok());

    let off_default = ReadAt::of(
        "aaaa111".parse().ok(),
        1,
        EndHostSnap {
            to_default: false,
            ..good_host.value
        },
    )
    .unwrap();
    assert!(EndPassRule::check_host_ready(&off_default, "orders#1").is_err());

    assert!(EndPassRule::validate_ask(true, "approve", false).is_err());
    assert!(EndPassRule::validate_ask(true, "none", false).is_ok());
    assert!(!EndPassRule::decide_ask_state("orders#1", true, true, false).unwrap());
    assert!(EndPassRule::decide_ask_state("orders#1", false, true, false).is_err());
    assert!(EndPassRule::decide_ask_state("orders#1", false, true, true).unwrap());
}

#[test]
fn triage_note_approval_hold_and_resolved_strip() {
    assert_eq!(
        EndPassRule::framed("abc1234def", false, "Fixed.\n"),
        "**Triage: head `abc1234`.** Nothing outstanding.\n\nFixed."
    );
    assert!(EndPassRule::holds_approval(
        Some("**Spec:**\n- missing guard"),
        &[]
    ));
    assert!(!EndPassRule::holds_approval(
        Some("**Other reviewers:**\n- question"),
        &[]
    ));
    assert_eq!(
        EndPassRule::no_approval(false, None, "comment", false),
        Some("Base is not the default branch: no approval")
    );
}
