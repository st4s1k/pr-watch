use super::*;

#[test]
fn press_target_front_busy_and_stop_decisions() {
    assert!(PressRule::decide_target(
        &TargetSnap {
            repo_and_number_ok: false,
            open: true,
            draft: false,
        },
        false,
        "orders #1",
    )
    .is_err());
    assert!(PressRule::decide_target(
        &TargetSnap {
            repo_and_number_ok: true,
            open: false,
            draft: false,
        },
        false,
        "orders #1",
    )
    .is_err());
    assert!(PressRule::decide_target(
        &TargetSnap {
            repo_and_number_ok: true,
            open: true,
            draft: true,
        },
        false,
        "orders #1",
    )
    .is_err());
    assert!(PressRule::decide_target(
        &TargetSnap {
            repo_and_number_ok: true,
            open: true,
            draft: true,
        },
        true,
        "orders #1",
    )
    .is_ok());

    assert_eq!(
        PressRule::front_early("o#1", "running", None, None, 0)
            .unwrap()
            .message,
        "o#1: review started"
    );
    assert_eq!(
        PressRule::front_early("o#1", "queued", Some("hours"), None, 0)
            .unwrap()
            .message,
        "o#1: queued, held by hours"
    );
    assert_eq!(
        PressRule::decide_busy_front("add", false, false, 4, 4),
        BusyFrontChoice::ReturnWaitingWithQuestion { add_kept: true }
    );
    assert_eq!(
        PressRule::decide_busy_front("wait", true, true, 1, 4),
        BusyFrontChoice::StartBusyAction("wait".into())
    );
    assert!(PressRule::decide_stop("queued", "o#1").unwrap());
    assert!(!PressRule::decide_stop("running", "o#1").unwrap());
    assert!(PressRule::decide_stop("ended", "o#1").is_err());
}
