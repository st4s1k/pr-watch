use crate::common;

use common::fixed::*;
use eframe::egui::{self, accesskit::Toggled};
use egui_kittest::{
    kittest::{NodeT, Queryable},
    Harness,
};
use prw_window::app::App;
use prw_window::myprs::MyPrs;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::Arc;

const CLAIMED_PRS_WORLD: &str = include_str!("worlds/my-prs-claimed.json");

fn window(
    name: &str,
) -> (
    Harness<'static, App>,
    Calls,
    Arc<std::sync::atomic::AtomicBool>,
) {
    let layout = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_file(&layout);
    let prs =
        serde_json::from_str::<MyPrs>(CLAIMED_PRS_WORLD).expect("valid claimed my-prs fixture");
    let feed = Fixed::new(prs, TICKETS_WORLD, REVIEWS_WORLD);
    let calls = Arc::clone(&feed.calls);
    let hold = Arc::clone(&feed.hold_presses);
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(1600.0, 900.0))
            .with_accessibility_check(true)
            .build_eframe(move |_cc| App::new(layout, Box::new(feed)));
    harness
        .state_mut()
        .focus_pane(prw_window::pane::Pane::Detail);
    harness.run_steps(4);
    (harness, calls, hold)
}

#[test]
fn claimed_card_disables_switches_hides_acts_and_asks_on_claim() {
    let (mut harness, calls, hold) = window("claimed-card.json");

    let cards = &harness.state().state.my_prs.as_ref().unwrap().band.cards;
    assert_eq!(
        cards[0].facts(false),
        ["API-12", "142 lines", "claimed by ORD-734-orders"]
    );
    assert_eq!(cards[0].age_words(), Some("1 h"));
    assert_eq!(cards[1].facts(false), ["API-15", "52 lines"]);

    harness
        .get_by_role_and_label(egui::Role::Button, "Retry upload on timeout")
        .click();
    harness.run_steps(4);

    harness.get_by_label("Claimed\u{a0}by\u{a0}ORD-734-orders\u{a0}· idle\u{a0}since\u{a0}01:22");
    harness
        .get_by_role_and_label(egui::Role::Button, "Automation")
        .click();
    harness.run_steps(4);

    let fix = harness.get_by_role_and_label(egui::Role::CheckBox, "Auto-fix");
    assert!(fix.accesskit_node().is_disabled());
    assert_eq!(fix.accesskit_node().toggled(), Some(Toggled::True));
    fix.hover();
    harness.run_steps(4);
    harness.get_by_label("Claimed by ORD-734-orders. Claim hands it to PR Watch.");

    let push = harness.get_by_role_and_label(egui::Role::CheckBox, "Auto-push");
    assert!(push.accesskit_node().is_disabled());
    assert_eq!(push.accesskit_node().toggled(), Some(Toggled::False));
    push.hover();
    harness.run_steps(4);
    harness.get_by_label("Claimed by ORD-734-orders. Claim hands it to PR Watch.");

    let review_now = harness.get_by_role_and_label(egui::Role::Link, "Review now");
    assert!(review_now.accesskit_node().is_disabled());
    review_now.hover();
    harness.run_steps(4);
    harness.get_by_label("Claimed by ORD-734-orders. Claim hands it to PR Watch.");

    assert_eq!(harness.get_all_by_label("Chat about api#221").count(), 2);
    harness.get_by_role_and_label(egui::Role::Link, "What it did");
    harness.get_by_label("Stages");
    for hidden in [
        "Send all to my session",
        "Stop telling",
        "Wait for someone",
        "Stop the ticket's session",
    ] {
        assert!(harness.query_by_label(hidden).is_none(), "{hidden}");
    }

    for fold_row in [
        "test",
        "Behind main",
        "Use the new name",
        "Lena: run it in the transaction",
        "Waits for Lena",
    ] {
        harness
            .get_by_role_and_label(egui::Role::Button, fold_row)
            .click();
        harness.run_steps(2);
    }
    harness.get_by_label("Good catch: the save is inside the transaction now.");
    harness.get_by_label("Lena: which orders count as gifts?");
    for hidden_act in [
        "Send to my session",
        "Mark this finding",
        "Re-run",
        "Solve",
        "Rebase now",
        "Mark done",
        "Mark this comment",
        "Post the answer",
        "Clear the wait",
        "Clear the after-wait",
    ] {
        assert!(
            harness.query_by_label(hidden_act).is_none(),
            "{hidden_act} should stay hidden on a claimed card"
        );
    }

    calls.lock().unwrap().clear();
    harness
        .get_by_role_and_label(egui::Role::Link, "Claim")
        .click();
    harness.run_steps(4);
    harness.get_by_label("Claim API-12 for PR Watch?");
    assert!(calls
        .lock()
        .unwrap()
        .iter()
        .all(|call| call.starts_with("GET ")));

    harness.get_by_label("Cancel").click();
    harness.run_steps(3);
    assert!(harness
        .query_by_label("Claim API-12 for PR Watch?")
        .is_none());
    assert!(calls
        .lock()
        .unwrap()
        .iter()
        .all(|call| call.starts_with("GET ")));

    hold.store(true, Ordering::SeqCst);
    harness
        .get_by_role_and_label(egui::Role::Link, "Claim")
        .click();
    harness.run_steps(4);
    harness
        .get_by_role_and_label(egui::Role::Button, "Claim")
        .click();
    harness.run_steps(3);
    harness.get_by_label("Claiming\u{2026}");
    assert!(calls
        .lock()
        .unwrap()
        .iter()
        .any(|call| call == "POST /api/tickets/unclaim"));
}
