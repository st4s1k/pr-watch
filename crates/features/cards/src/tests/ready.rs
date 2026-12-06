use prw_core::checkouts::{FIX_STOPPED, LEFTOVERS_ACT, REBASE_STOPPED, UNSAVED};
use prw_core::store;
use prw_pr::picture::Picture;
use prw_pr::pr::Pr;
use serde_json::{json, Value};

use super::Ready;
use crate::card::Card;
use crate::items::Items;
use crate::merge_notes::MergeNotes;
use crate::push_notes::PushNotes;
use crate::review_notes::ReviewNotes;

const KEY: &str = "orders#167";

fn card(state: Pr, why: &str, pic: Picture) -> Card {
    let conn = store::open(std::path::Path::new(":memory:")).unwrap();
    Card {
        key: KEY.into(),
        repo: "orders".into(),
        number: prw_core::PrNumber::new(167),
        state,
        word: String::new(),
        owner: "app".into(),
        since: 0,
        read_at: 0,
        parked: false,
        why: why.into(),
        items: Items::of(&conn, KEY, &[]).unwrap(),
        ended: false,
        auto_fix: true,
        review: ReviewNotes::default(),
        push: PushNotes::of(&conn, KEY).unwrap(),
        merge: MergeNotes::of(&conn, KEY, &pic).unwrap(),
        questions: Vec::new(),
        said: json!({}),
        author_name: String::new(),
        level: "",
        level_why: String::new(),
        fix_starts: None,
        ended_fixes: Vec::new(),
        claim: None,
        stopped_left: None,
        hand: Value::Null,
        pic,
    }
}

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
        head: "abc1234".into(),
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
