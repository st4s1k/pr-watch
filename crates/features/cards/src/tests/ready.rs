use prw_pr::picture::Picture;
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
