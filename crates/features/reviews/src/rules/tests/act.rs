use prw_pr::readat::ReadAt;
use prw_store::decision::Change;

use super::*;

fn queue_read(head: &str, snap: QueueSnap) -> ReadAt<QueueSnap> {
    ReadAt::of(head.parse().ok(), 1, snap).unwrap()
}

#[test]
fn reviewable_and_dead_session_rules() {
    assert!(!ActRule::reviewable_for(
        &ReviewableSnap {
            is_open: false,
            mine: false,
            draft: false,
        },
        false,
        true
    ));
    assert!(ActRule::reviewable_for(
        &ReviewableSnap {
            is_open: true,
            mine: true,
            draft: true,
        },
        true,
        true
    ));
    assert!(!ActRule::reviewable_for(
        &ReviewableSnap {
            is_open: true,
            mine: true,
            draft: false,
        },
        false,
        false
    ));
    assert!(!ActRule::reviewable_for(
        &ReviewableSnap {
            is_open: true,
            mine: false,
            draft: true,
        },
        false,
        true
    ));
    assert!(!ActRule::reviewable_for(
        &ReviewableSnap {
            is_open: true,
            mine: false,
            draft: false,
        },
        true,
        true
    ));
    assert!(ActRule::reviewable_for(
        &ReviewableSnap {
            is_open: true,
            mine: false,
            draft: false,
        },
        false,
        false
    ));

    assert!(ActRule::out_of_date(true, false, false));
    assert!(!ActRule::out_of_date(false, false, false));
    assert_eq!(ActRule::dead_session_cause(true), StopCause::AppError);
    assert_eq!(ActRule::dead_session_cause(false), StopCause::Interrupted);
}

#[test]
fn queue_if_needed_pins_head_and_guards_states() {
    let base = QueueSnap {
        pass_state: None,
        blocks: QueueBlocks {
            first_look_holds: false,
            stops_waits: false,
        },
        out_of_date: false,
        has_news: false,
        ended_head: Some("aaaa111".into()),
        by_itself: true,
        too_big: None,
    };

    let same_head = queue_read("aaaa111", base);
    assert_eq!(
        ActRule::decide_queue_if_needed(&same_head, "o#1").1,
        QueueStep::Skip
    );

    let moved_head = queue_read(
        "bbbb222",
        QueueSnap {
            pass_state: None,
            blocks: QueueBlocks {
                first_look_holds: false,
                stops_waits: false,
            },
            out_of_date: false,
            has_news: false,
            ended_head: Some("aaaa111".into()),
            by_itself: true,
            too_big: None,
        },
    );
    let (dec, step) = ActRule::decide_queue_if_needed(&moved_head, "o#1");
    assert_eq!(step, QueueStep::Queue);
    assert_eq!(
        dec.changes,
        vec![Change::Clear {
            kind: NOT_STARTED,
            key: "o#1".into(),
        }]
    );

    let too_big = queue_read(
        "bbbb222",
        QueueSnap {
            too_big: Some("900 lines is over 500".into()),
            ..moved_head.value
        },
    );
    let (big_dec, big_step) = ActRule::decide_queue_if_needed(&too_big, "o#1");
    assert_eq!(big_step, QueueStep::TooBig);
    assert_eq!(big_dec.changes.len(), 1);

    let forget = queue_read(
        "bbbb222",
        QueueSnap {
            by_itself: false,
            ..too_big.value
        },
    );
    assert_eq!(
        ActRule::decide_queue_if_needed(&forget, "o#1").1,
        QueueStep::ForgetAndClear
    );
}

#[test]
fn a_review_is_out_of_date_for_any_one_of_its_reasons_alone() {
    assert!(!ActRule::out_of_date(false, false, false));
    assert!(ActRule::out_of_date(true, false, false));
    assert!(ActRule::out_of_date(false, true, false));
    assert!(ActRule::out_of_date(false, false, true));
}
