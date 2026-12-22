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
        PressRule::front_early("o#1", "queued", Some(Reason::Hours), None, 0)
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

#[test]
fn the_auto_review_message_says_which_way_the_switch_now_stands() {
    assert!(PressRule::auto_message(true).starts_with("Auto review on"));
    assert!(PressRule::auto_message(false).starts_with("Auto review off"));
}

#[test]
fn a_queued_review_waits_at_the_front_only_while_a_worker_is_free() {
    let front = PressRule::front_early("orders #1", "queued", None, None, 1).unwrap();
    assert!(front.ok);
    assert!(
        front.message.contains("waits at the front"),
        "{}",
        front.message
    );
    assert!(PressRule::front_early("orders #1", "queued", None, None, 0).is_none());
}

#[test]
fn a_busy_front_asks_unless_its_answer_is_kept_and_add_stops_at_its_limit() {
    let ask = |add_kept: bool| BusyFrontChoice::ReturnWaitingWithQuestion { add_kept };
    let start = |how: &str| BusyFrontChoice::StartBusyAction(how.into());
    assert_eq!(
        PressRule::decide_busy_front("ask", false, false, 1, 4),
        ask(false)
    );
    assert_eq!(
        PressRule::decide_busy_front("add", true, false, 1, 4),
        ask(true)
    );
    assert_eq!(
        PressRule::decide_busy_front("add", false, false, 1, 4),
        start("add")
    );
    assert_eq!(
        PressRule::decide_busy_front("add", false, true, 4, 4),
        ask(false)
    );
    assert_eq!(
        PressRule::decide_busy_front("queue", false, false, 4, 4),
        start("queue")
    );
}
