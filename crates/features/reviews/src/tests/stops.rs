use super::*;
use crate::rules::pass::ByHand;
use crate::sessionworld::{World, KEY, NOW};
use prw_pr::engine::PASS_SHORT;
use prw_store::door::Call;

const HEAD: &str = "abc1230";

fn nothing(_: &mut World) {}

fn short_pass(w: &mut World) {
    keep::Keep::on(&w.conn)
        .note_put(PASS_SHORT, KEY, &format!("conflict\t{HEAD}"))
        .unwrap();
}

fn tried_at(w: &mut World, head: &str) {
    keep::Keep::on(&w.conn)
        .note_put(LIMIT_STOP, KEY, head)
        .unwrap();
}

fn tried_at_this_head(w: &mut World) {
    tried_at(w, HEAD);
}

fn tried_at_an_older_head(w: &mut World) {
    tried_at(w, "0000999");
}

fn closed(w: &mut World) {
    Call {
        tbl: "pr",
        key: KEY,
        event: "closed",
        by: "check",
        version: None,
        why: Some("closed"),
        job_kind: None,
    }
    .send(&mut w.conn, &w.reg, NOW)
    .unwrap();
}

#[test]
fn a_pass_is_tried_again_once_per_head_and_never_after_your_stop() {
    type Setup = fn(&mut World);
    let cases: [(&str, StopCause, Setup, bool); 6] = [
        ("first stop", StopCause::NoAnswer, nothing, true),
        (
            "tried at an older head",
            StopCause::NoAnswer,
            tried_at_an_older_head,
            true,
        ),
        ("your Stop", StopCause::StopPressed, nothing, false),
        ("short pass", StopCause::NoAnswer, short_pass, false),
        (
            "tried at this head",
            StopCause::NoAnswer,
            tried_at_this_head,
            false,
        ),
        ("closed PR", StopCause::NoAnswer, closed, false),
    ];
    for (name, cause, setup, expected) in cases {
        let mut w = World::new("tries-again");
        w.watched();
        w.running("orders-301-review");
        setup(&mut w);
        let stop = w.ctx(|_, _, _, ctx| Stops::judge(ctx, KEY, cause).unwrap());
        assert_eq!(stop.next == Next::TriesAgain, expected, "{name}");
    }
}

#[test]
fn a_pass_tried_again_waits_as_it_was_asked() {
    for by_hand in [ByHand::No, ByHand::First, ByHand::Whole] {
        let mut w = World::new("retry-asked");
        w.watched();
        w.running("orders-301-review");
        w.ctx(|_, _, _, ctx| {
            ReviewPass::of(KEY)
                .started(ctx, "orders-301-review", by_hand)
                .unwrap();
            assert!(Stops::record(ctx, KEY, StopCause::NoAnswer).unwrap());
        });
        let entry = Entry::get(&w.conn, KEY).unwrap().unwrap();
        assert!(entry.retry);
        assert_eq!(entry.by_hand(), by_hand);
        assert_eq!(entry.asked.is_some(), by_hand != ByHand::No);
    }
}
