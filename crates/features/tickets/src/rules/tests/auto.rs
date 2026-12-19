use super::*;

const KEY: &str = "PRJ-4";

fn planned(by_hand: bool, room: usize, idle: Option<bool>) -> Planned<'static> {
    Planned {
        key: KEY,
        fresh: true,
        blocked: false,
        by_hand,
        room,
        idle,
    }
}

fn starts(start: Start) -> Decision {
    Decision {
        changes: Vec::new(),
        actions: vec![Action::StartSession {
            key: KEY.into(),
            start,
        }],
    }
}

#[test]
fn a_fresh_ticket_with_room_starts_its_plan() {
    assert_eq!(planned(false, 1, None).decide(), Ok(starts(Start::Plan)));
    assert_eq!(planned(false, 0, None).decide(), Ok(Decision::default()));
}

#[test]
fn a_ticket_already_seen_is_left_alone() {
    let mut seen = planned(false, 1, None);
    seen.fresh = false;
    assert_eq!(seen.decide(), Ok(Decision::default()));
}

#[test]
fn a_blocked_ticket_waits_for_its_sibling_unless_started_by_hand() {
    let mut blocked = planned(false, 1, None);
    blocked.blocked = true;
    assert_eq!(
        blocked.decide(),
        Ok(Decision {
            changes: Vec::new(),
            actions: vec![Action::WaitForSibling(KEY.into())],
        })
    );
    blocked.by_hand = true;
    assert_eq!(blocked.decide(), Ok(Decision::default()));
}

#[test]
fn a_ticket_started_by_hand_asks_whether_it_is_idle_and_starts_only_then() {
    assert_eq!(planned(true, 1, None).decide(), Err(NeedsIdle));
    assert_eq!(
        planned(true, 1, Some(true)).decide(),
        Ok(starts(Start::Plan))
    );
    assert_eq!(
        planned(true, 1, Some(false)).decide(),
        Ok(Decision::default())
    );
    assert_eq!(planned(true, 0, None).decide(), Ok(Decision::default()));
}

#[test]
fn a_ready_plan_is_built_unless_a_claim_holds_it_or_a_failed_start_waits() {
    assert_eq!(
        Ready {
            key: KEY,
            held: false,
            failed_at: None,
            now: 1000,
        }
        .decide(),
        starts(Start::Build)
    );
    assert_eq!(
        Ready {
            key: KEY,
            held: true,
            failed_at: None,
            now: 1000,
        }
        .decide(),
        Decision::default()
    );
    assert_eq!(
        Ready {
            key: KEY,
            held: false,
            failed_at: Some(500),
            now: 500 + RETRY_WAIT - 1,
        }
        .decide(),
        Decision::default()
    );
    assert_eq!(
        Ready {
            key: KEY,
            held: false,
            failed_at: Some(500),
            now: 500 + RETRY_WAIT,
        }
        .decide(),
        starts(Start::Build)
    );
}
