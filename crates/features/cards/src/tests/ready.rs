use prw_pr::picture::{AskEvent, Checks, Picture, Review};
use prw_pr::pr::Pr;
use prw_store::checkouts::{FIX_STOPPED, LEFTOVERS_ACT, REBASE_STOPPED, UNSAVED};
use serde_json::Value;

use super::Ready;
use crate::card::Card;
use crate::onecard::card;

fn points(card: &Card, number: u64) -> Vec<Value> {
    let ready = Ready::new(card).json();
    ready["missing"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|point| point["point"] == number)
        .cloned()
        .collect()
}

fn behind(conflicts: bool) -> Picture {
    Picture {
        head: "abc1234".parse().ok(),
        main_diff: prw_pr::picture::MainDiff {
            behind_main: !conflicts,
            conflicts,
        },
        ..Picture::default()
    }
}

#[test]
fn a_pr_behind_main_offers_rebase_now() {
    let card = card(Pr::BehindMain, "", behind(false));
    let found = points(&card, 6);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0]["kind"], "behind");
    assert_eq!(found[0]["act"], "Rebase now");
}

#[test]
fn a_conflict_card_has_no_rebase_now() {
    let card = card(Pr::ConflictsWithMain, "", behind(true));
    let found = points(&card, 6);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0]["kind"], "conflict");
    assert_eq!(found[0]["say"], "Conflicts with main · PR Watch");
    assert_eq!(found[0]["act"], Value::Null, "{found:?}");
}

#[test]
fn a_your_call_from_leftover_files_names_the_menu_for_set_aside_and_keep() {
    let why = format!("{FIX_STOPPED} 3 times: {UNSAVED}: /work/orders-167");
    let card = card(Pr::YourCall, &why, Picture::default());
    let call = points(&card, 7);
    assert_eq!(call.len(), 1, "{call:?}");
    assert_eq!(call[0]["say"], "Leftover files block the fix");
    assert_eq!(call[0]["act"], LEFTOVERS_ACT);
    assert_eq!(call[0]["owner"], "you");
}

#[test]
fn a_stopped_rebase_from_leftover_files_names_the_same_menu() {
    let why = format!("{REBASE_STOPPED}: {UNSAVED}: /work/orders-167. Keep or Throw away");
    let card = card(Pr::YourCall, &why, Picture::default());
    let call = points(&card, 7);
    assert_eq!(call.len(), 1, "{call:?}");
    assert_eq!(call[0]["say"], "Leftover files block the rebase");
    assert_eq!(call[0]["act"], LEFTOVERS_ACT);
    assert_eq!(call[0]["owner"], "you");
}

const ASKED_AT: &str = "2026-12-03T10:11:00Z";
const SIX: [&str; 6] = ["ann", "bo", "cy", "di", "ed", "fa"];

fn asked(login: &str, at: &str) -> AskEvent {
    AskEvent {
        login: login.into(),
        at: at.into(),
        removed: false,
    }
}

fn review(by: &str, head: &str) -> Review {
    Review {
        by: by.into(),
        state: "COMMENTED".into(),
        head: head.parse().ok(),
        ..Review::default()
    }
}

fn waiting(requested: &[&str], asks: Vec<AskEvent>, reviews: Vec<Review>) -> Value {
    approval_of(Picture {
        requested: requested.iter().map(ToString::to_string).collect(),
        asks,
        reviews,
        ..open()
    })
}

fn open() -> Picture {
    Picture {
        author: "me".into(),
        head: "abc1234".parse().ok(),
        ..Picture::default()
    }
}

fn approval_of(pic: Picture) -> Value {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let ready = Ready::new(&card(Pr::InReview, "", pic)).json();
    let items = ready["line"]["items"].as_array().unwrap();
    let approval = items.iter().find(|item| item["kind"] == "approval");
    approval.unwrap().clone()
}

fn six_events() -> Vec<AskEvent> {
    SIX.iter()
        .enumerate()
        .map(|(at, login)| asked(login, &format!("2026-12-03T1{at}:11:00Z")))
        .collect()
}

#[test]
fn six_asked_nobody_reviewed() {
    let item = waiting(&SIX, six_events(), Vec::new());
    assert_eq!(
        item["say"],
        "waits for approval · 6 asked since Dec 3 10:11 · nobody has reviewed yet"
    );
    assert_eq!(item["since"], ASKED_AT);
}

#[test]
fn two_of_six_reviewed() {
    let reviews = vec![
        review("ann", "abc1234"),
        review("bo", "abc1234"),
        review("cy", "01d1234"),
        review("ci[bot]", "abc1234"),
    ];
    let item = waiting(&SIX[2..], six_events(), reviews);
    assert_eq!(
        item["say"],
        "waits for approval · 6 asked since Dec 3 10:11 · 2 reviewed"
    );
}

#[test]
fn nobody_asked_says_so() {
    let item = waiting(&[], Vec::new(), Vec::new());
    assert_eq!(item["say"], "nobody asked yet");
}

#[test]
fn nobody_asked_keeps_the_running_checks() {
    let item = approval_of(Picture {
        checks: Checks {
            pending: 1,
            ..Checks::default()
        },
        ..open()
    });
    assert_eq!(item["say"], "waits for checks · nobody asked yet");
}

#[test]
fn asked_by_hand_reads_timeline() {
    let item = waiting(&["ann"], vec![asked("ann", ASKED_AT)], Vec::new());
    assert_eq!(
        item["say"],
        "waits for approval · 1 asked since Dec 3 10:11 · nobody has reviewed yet"
    );
}

#[test]
fn prior_review_on_older_head_says_nobody_has_reviewed_this_push_yet() {
    let item = waiting(
        &["ann"],
        vec![asked("ann", ASKED_AT)],
        vec![review("ann", "01d1234")],
    );
    assert_eq!(
        item["say"],
        "waits for approval · 1 asked since Dec 3 10:11 · nobody has reviewed this push yet"
    );

    let mut mine = review("bo", "01d1234");
    mine.mine = true;
    let ignored = waiting(
        &["ann"],
        vec![asked("ann", ASKED_AT)],
        vec![review("ci[bot]", "01d1234"), review("me", "01d1234"), mine],
    );
    assert_eq!(
        ignored["say"],
        "waits for approval · 1 asked since Dec 3 10:11 · nobody has reviewed yet"
    );
}

fn draft(app_draft: bool) -> Picture {
    Picture {
        flags: prw_pr::picture::PrFlags {
            draft: true,
            ..Default::default()
        },
        drafter: if app_draft {
            prw_pr::picture::Drafter::App
        } else {
            prw_pr::picture::Drafter::You
        },
        ..Picture::default()
    }
}

#[test]
fn a_marked_draft_at_work_has_no_draft_point() {
    let card = card(Pr::WaitsForApproval, "", draft(true));
    assert_eq!(points(&card, 4), Vec::<Value>::new());
}

#[test]
fn a_marked_draft_in_your_call_keeps_the_mark_ready_press() {
    let card = card(Pr::YourCall, "", draft(true));
    let found = points(&card, 4);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0]["say"], "It is a draft · you");
    assert_eq!(found[0]["act"], "Mark it ready on GitHub");
}

#[test]
fn a_draft_you_opened_keeps_the_mark_ready_press_at_work() {
    let card = card(Pr::Draft, "", draft(false));
    assert_eq!(points(&card, 4).len(), 1);
}
