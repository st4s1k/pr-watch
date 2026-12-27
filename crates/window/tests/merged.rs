use crate::common;

use common::watching::{merged_world, window, Answer, Seen, Watching};
use eframe::egui;
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;
use prw_window::app::App;
use prw_window::folds::Folds;
use prw_window::merged::{
    Can, MergedAnswer, MergedBranch, MergedBranchResult, MergedPr, MergedPress, MergedPressed,
};
use prw_window::pane::Pane;
use std::sync::{Arc, Mutex};

fn mine_window(name: &str, prw: Watching) -> Harness<'static, App> {
    let mut harness = window(name, prw);
    harness.run_steps(6);
    harness
}

fn reviews_window(name: &str, prw: Watching) -> Harness<'static, App> {
    let mut harness = window(name, prw);
    harness.state_mut().close_pane(Pane::List);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().focus_pane(Pane::Reviews);
    harness.run_steps(8);
    harness
}

fn pr(repo: &str, number: u64) -> MergedPr {
    MergedPr {
        repo: repo.into(),
        pr: prw_types::PrNumber::new(number),
    }
}

fn branch(repo: &str, number: u64, tip: &str) -> MergedBranch {
    MergedBranch {
        pr: pr(repo, number),
        tip: tip.parse().ok(),
    }
}

fn presses(seen: &Arc<Mutex<Seen>>) -> Vec<MergedPress> {
    seen.lock().unwrap().merged_presses.clone()
}

fn shown(harness: &Harness<'static, App>, label: &str) -> bool {
    harness.query_by_label(label).is_some()
}

fn hover(harness: &mut Harness<'static, App>, title: &str) {
    harness.get_by_label(title).hover();
    harness.run_steps(3);
}

const CART: &str = "Keep the cart across sign-in";
const PRICE: &str = "Use the live price";
const GONE: &str = "Drop the cache";
const BUMP: &str = "Bump the client";
const OLDER: &str = "Rename a column";

#[test]
fn the_world_has_two_lists_a_line_can_delete_a_branch_of_or_not() {
    let world = merged_world();
    let theirs = world.prs.as_ref().unwrap();
    assert_eq!((theirs.heading.as_str(), theirs.count), ("Merged today", 4));
    assert_eq!(theirs.older_word.as_deref(), Some("1 more from yesterday"));
    let can = |at: usize| theirs.rows[at].delete.as_ref().map(|delete| delete.can);
    assert_eq!(
        [can(0), can(1), can(2), can(3)],
        [Some(Can::Offer), Some(Can::Used), None, Some(Can::Offer)]
    );
    assert_eq!(world.mine.as_ref().unwrap().rows.len(), 2);
    assert!(
        MergedAnswer::default().prs.is_none(),
        "a list with nothing is left out"
    );
}

#[cfg(feature = "plus")]
#[test]
fn your_merged_prs_close_my_prs_and_those_of_others_close_pr_reviews() {
    let (prw, _) = Watching::new();
    let harness = mine_window("merged-mine.json", prw);
    harness.get_by_role_and_label(egui::Role::Heading, "Merged today 2");
    harness.get_by_role_and_label(egui::Role::Label, "Fix the export");
    assert!(
        !shown(&harness, CART),
        "the lists of others are not in My PRs"
    );

    let (prw, _) = Watching::new();
    let harness = reviews_window("merged-reviews.json", prw);
    harness.get_by_role_and_label(egui::Role::Heading, "Merged today 4");
    harness.get_by_label("1 more from yesterday");
    harness.get_by_role_and_label(egui::Role::Label, CART);
    assert!(
        !shown(&harness, "Fix the export"),
        "yours are not in PR reviews"
    );
}

#[test]
fn a_list_with_nothing_merged_is_left_out() {
    let (prw, seen) = Watching::new();
    let prw = prw.merged_answers(vec![Ok(MergedAnswer::default())]);
    let harness = mine_window("merged-none.json", prw);
    if cfg!(feature = "plus") {
        harness.get_by_label("No open PRs of yours in the watched repos.");
    } else {
        harness.get_by_label("Cancel an order once its refund clears");
    }
    assert!(
        !seen.lock().unwrap().merged_reads.is_empty(),
        "the merged list was asked"
    );
    assert!(
        harness.state().state.merged.answer().is_some(),
        "the merged answer landed"
    );
    assert!(harness.query_by_role(egui::Role::Heading).is_none());
}

#[test]
fn a_line_says_its_repo_number_who_merged_it_and_when_and_a_gone_branch_and_a_refusal() {
    let (prw, _) = Watching::new();
    let harness = reviews_window("merged-line.json", prw);
    harness.get_by_label("web #75 \u{b7} by sam \u{b7} 14:41");
    harness.get_by_label("web #80 \u{b7} by sam \u{b7} 10:12 \u{b7} branch deleted");
    harness.get_by_label("feature/bump not deleted: Protected branch (HTTP 422)");
}

#[test]
fn what_merged_before_today_folds_and_the_fold_stays_as_you_left_it() {
    let (prw, seen) = Watching::new();
    let mut harness = reviews_window("merged-fold.json", prw);
    assert!(!shown(&harness, OLDER), "folded at start");
    harness.get_by_label("1 more from yesterday").click();
    harness.run_steps(4);
    harness.get_by_label(OLDER);
    assert!(harness
        .state()
        .state
        .folds
        .open(&Folds::merged("prs"), false));
    let before = seen.lock().unwrap().merged_reads.len();
    harness.state_mut().read_my_prs();
    harness.run_steps(8);
    assert!(
        seen.lock().unwrap().merged_reads.len() > before,
        "the round read the lists"
    );
    harness.get_by_label(OLDER);
}

#[test]
fn the_lists_are_read_once_they_show_and_with_each_round_but_not_while_none_shows() {
    let (prw, seen) = Watching::new();
    let mut harness = mine_window("merged-reads.json", prw);
    let reads = |seen: &Arc<Mutex<Seen>>| seen.lock().unwrap().merged_reads.len();
    assert!(reads(&seen) >= 1, "read as My PRs shows");
    harness.state_mut().focus_pane(Pane::Draft);
    harness.state_mut().close_pane(Pane::Detail);
    harness.run_steps(4);
    let before = reads(&seen);
    harness.state_mut().read_my_prs();
    harness.run_steps(8);
    assert_eq!(reads(&seen), before, "neither My PRs nor PR reviews shows");
    harness.state_mut().focus_pane(Pane::Reviews);
    harness.run_steps(8);
    assert!(reads(&seen) > before, "PR reviews shows them again");
}

#[test]
fn hovering_a_line_shows_delete_branch_and_the_cross() {
    let (prw, _) = Watching::new();
    let mut harness = reviews_window("merged-hover.json", prw);
    assert!(!shown(&harness, "Remove web#75 from this page"));
    assert!(harness.query_by_label_contains("Delete branch").is_none());
    hover(&mut harness, CART);
    harness.get_by_role_and_label(egui::Role::Button, "Remove web#75 from this page");
    harness.get_by_role_and_label(egui::Role::Link, "Delete branch \u{b7} 2 new commits");
    assert!(
        !shown(&harness, "Remove web#81 from this page"),
        "only the line under the pointer"
    );
}

#[test]
fn a_line_whose_branch_is_gone_has_no_delete_branch() {
    let (prw, _) = Watching::new();
    let mut harness = reviews_window("merged-gone.json", prw);
    hover(&mut harness, GONE);
    harness.get_by_role_and_label(egui::Role::Button, "Remove web#80 from this page");
    assert!(harness.query_by_label_contains("Delete branch").is_none());
}

#[test]
fn a_branch_an_open_pr_is_on_has_a_delete_branch_that_cannot_be_pressed() {
    let (prw, seen) = Watching::new();
    let mut harness = reviews_window("merged-used.json", prw);
    hover(&mut harness, PRICE);
    let button = harness.get_by_role_and_label(egui::Role::Link, "Delete branch");
    assert!(button.accesskit_node().is_disabled());
    button.click();
    harness.run_steps(4);
    assert!(harness
        .query_by_label("Delete feature/price on GitHub?")
        .is_none());
    assert_eq!(presses(&seen), []);
}

#[test]
fn the_cross_takes_a_line_off_at_once_and_sends_one_press() {
    let (prw, seen) = Watching::new();
    let mut harness = reviews_window("merged-remove.json", prw.holding_merged_presses());
    hover(&mut harness, CART);
    harness
        .get_by_role_and_label(egui::Role::Button, "Remove web#75 from this page")
        .click();
    harness.run_steps(4);
    assert!(!shown(&harness, CART), "gone before prw answers");
    assert_eq!(presses(&seen), [MergedPress::Remove(pr("web", 75))]);
    harness.get_by_role_and_label(egui::Role::Heading, "Merged today 3");
}

#[test]
fn a_press_prw_took_leaves_the_line_off_after_the_read_that_follows() {
    let (prw, seen) = Watching::new();
    let mut after = merged_world();
    after.prs.as_mut().unwrap().rows.remove(0);
    let prw = prw.merged_after_press(after);
    let mut harness = reviews_window("merged-remove-ok.json", prw);
    hover(&mut harness, CART);
    harness
        .get_by_role_and_label(egui::Role::Button, "Remove web#75 from this page")
        .click();
    harness.run_steps(8);
    assert!(!shown(&harness, CART));
    assert!(
        seen.lock().unwrap().merged_reads.len() >= 2,
        "read again after the press"
    );
    harness.get_by_role_and_label(egui::Role::Heading, "Merged today 3");
}

fn without(key: &str) -> MergedAnswer {
    let mut world = merged_world();
    for list in [world.prs.as_mut(), world.mine.as_mut()]
        .into_iter()
        .flatten()
    {
        list.rows.retain(|row| row.key != key);
        list.older.retain(|row| row.key != key);
    }
    world
}

fn branch_gone(keys: &[&str]) -> MergedAnswer {
    let mut world = merged_world();
    for list in [world.prs.as_mut(), world.mine.as_mut()]
        .into_iter()
        .flatten()
    {
        for row in list
            .rows
            .iter_mut()
            .chain(list.older.iter_mut())
            .filter(|row| keys.contains(&row.key.as_str()))
        {
            row.gone = true;
            row.delete = None;
        }
    }
    world
}

fn reads(seen: &Arc<Mutex<Seen>>) -> usize {
    seen.lock().unwrap().merged_reads.len()
}

fn remove_cart(harness: &mut Harness<'static, App>) {
    hover(harness, CART);
    harness
        .get_by_role_and_label(egui::Role::Button, "Remove web#75 from this page")
        .click();
    harness.run_steps(8);
}

fn delete_cart_branch(harness: &mut Harness<'static, App>) {
    hover(harness, CART);
    harness
        .get_by_role_and_label(egui::Role::Link, "Delete branch \u{b7} 2 new commits")
        .click();
    harness.run_steps(3);
    harness
        .get_by_role_and_label(egui::Role::Button, "Delete branch")
        .click();
    harness.run_steps(4);
}

fn read_again(harness: &mut Harness<'static, App>, seen: &Arc<Mutex<Seen>>) {
    let before = reads(seen);
    harness.state_mut().read_my_prs();
    harness.run_steps(8);
    assert!(reads(seen) > before, "the lists were read again");
}

#[test]
fn a_removed_line_stays_off_while_the_read_after_the_press_still_holds_it() {
    let (prw, seen) = Watching::new();
    let prw = prw.merged_after_presses(vec![merged_world()]);
    let mut harness = reviews_window("merged-remove-stale.json", prw);
    let before = reads(&seen);
    remove_cart(&mut harness);
    assert_eq!(presses(&seen), [MergedPress::Remove(pr("web", 75))]);
    assert!(reads(&seen) > before, "read again after the press");
    assert!(
        !shown(&harness, CART),
        "the read after the press still holds the line"
    );
    harness.get_by_role_and_label(egui::Role::Heading, "Merged today 3");
}

#[test]
fn a_removed_line_shows_again_only_after_a_read_without_it() {
    let (prw, seen) = Watching::new();
    let prw = prw.merged_after_presses(vec![merged_world(), without("web#75"), merged_world()]);
    let mut harness = reviews_window("merged-remove-then.json", prw);
    remove_cart(&mut harness);
    assert!(!shown(&harness, CART), "the stale read");
    read_again(&mut harness, &seen);
    assert!(!shown(&harness, CART), "the read without it");
    read_again(&mut harness, &seen);
    harness.get_by_label(CART);
}

#[test]
fn clear_all_keeps_every_line_off_while_the_read_after_the_press_still_holds_them() {
    let (prw, seen) = Watching::new();
    let prw = prw.merged_after_presses(vec![merged_world()]);
    let mut harness = reviews_window("merged-clear-stale.json", prw);
    let before = reads(&seen);
    harness
        .get_by_role_and_label(egui::Role::Link, "Clear all")
        .click();
    harness.run_steps(8);
    assert_eq!(presses(&seen).len(), 1);
    assert!(reads(&seen) > before, "read again after the press");
    for title in [CART, PRICE, GONE, BUMP] {
        assert!(!shown(&harness, title), "{title}");
    }
}

#[test]
fn a_deleted_branch_reads_deleting_until_a_read_shows_it_gone() {
    let (prw, seen) = Watching::new();
    let prw = prw.merged_after_presses(vec![merged_world(), branch_gone(&["web#75"])]);
    let mut harness = reviews_window("merged-yes-stale.json", prw);
    delete_cart_branch(&mut harness);
    assert_eq!(
        presses(&seen),
        [MergedPress::Branch(branch("web", 75, "a1b2c3d"))]
    );
    hover(&mut harness, CART);
    harness.get_by_role_and_label(egui::Role::Link, "Deleting\u{2026}");
    read_again(&mut harness, &seen);
    hover(&mut harness, CART);
    assert!(harness.query_by_label("Deleting\u{2026}").is_none());
    harness.get_by_label("web #75 \u{b7} by sam \u{b7} 14:41 \u{b7} branch deleted");
}

#[test]
fn a_change_on_pr_reviews_shows_a_deleted_branch_gone_before_the_round() {
    let (prw, seen) = Watching::new();
    let (prw, notify) = prw.with_changes();
    let prw = prw.merged_after_presses(vec![merged_world(), branch_gone(&["web#75"])]);
    let mut harness = reviews_window("merged-yes-change.json", prw);
    delete_cart_branch(&mut harness);
    hover(&mut harness, CART);
    harness.get_by_role_and_label(egui::Role::Link, "Deleting\u{2026}");
    let rounds = seen.lock().unwrap().my_prs_reads;
    notify.send(()).unwrap();
    harness.run_steps(4);
    assert_eq!(seen.lock().unwrap().my_prs_reads, rounds, "no round ran");
    assert!(harness.query_by_label("Deleting\u{2026}").is_none());
    harness.get_by_label("web #75 \u{b7} by sam \u{b7} 14:41 \u{b7} branch deleted");
}

#[test]
fn a_change_reads_the_merged_lists_once_while_pr_reviews_shows() {
    let (prw, seen) = Watching::new();
    let (prw, notify) = prw.with_changes();
    let mut harness = reviews_window("merged-change-reviews.json", prw);
    let before = reads(&seen);
    let rounds = seen.lock().unwrap().my_prs_reads;
    notify.send(()).unwrap();
    harness.run_steps(4);
    assert_eq!(seen.lock().unwrap().my_prs_reads, rounds, "no round ran");
    assert_eq!(reads(&seen), before + 1);
}

#[cfg(feature = "plus")]
#[test]
fn a_change_reads_the_merged_lists_once_while_my_prs_shows() {
    let (prw, seen) = Watching::new();
    let (prw, notify) = prw.with_changes();
    let mut harness = mine_window("merged-change-mine.json", prw);
    let before = reads(&seen);
    notify.send(()).unwrap();
    harness.run_steps(4);
    assert_eq!(reads(&seen), before + 1);
}

#[test]
fn a_line_prw_refused_to_remove_comes_back_with_its_reason() {
    let (prw, _) = Watching::new();
    let prw = prw.merged_press_answers(vec![Err("the dashboard did not answer".into())]);
    let mut harness = reviews_window("merged-remove-no.json", prw);
    hover(&mut harness, CART);
    harness
        .get_by_role_and_label(egui::Role::Button, "Remove web#75 from this page")
        .click();
    harness.run_steps(8);
    harness.get_by_label(CART);
    harness.get_by_label("Not removed: the dashboard did not answer");
}

#[cfg(feature = "plus")]
#[test]
fn clear_all_sends_one_press_with_every_line_and_asks_nothing() {
    let (prw, seen) = Watching::new();
    let mut harness = mine_window("merged-clear.json", prw.holding_merged_presses());
    harness
        .get_by_role_and_label(egui::Role::Link, "Clear all")
        .click();
    harness.run_steps(4);
    assert_eq!(
        presses(&seen),
        [MergedPress::Clear(vec![pr("api", 358), pr("api", 89)])]
    );
    assert!(
        harness.query_by_role(egui::Role::Heading).is_none(),
        "the list is off at once"
    );
}

#[test]
fn clear_all_of_a_list_leaves_the_other_alone() {
    let (prw, seen) = Watching::new();
    let mut harness = reviews_window("merged-clear-theirs.json", prw.holding_merged_presses());
    harness
        .get_by_role_and_label(egui::Role::Link, "Clear all")
        .click();
    harness.run_steps(4);
    let sent = presses(&seen);
    let MergedPress::Clear(prs) = &sent[0] else {
        panic!("{sent:?}")
    };
    assert_eq!(
        prs.len(),
        5,
        "the five lines of others, none of yours: {prs:?}"
    );
    assert!(!prs.contains(&pr("api", 358)));
}

#[test]
fn delete_branch_sends_nothing_before_its_yes_and_cancel_sends_nothing() {
    let (prw, seen) = Watching::new();
    let mut harness = reviews_window("merged-ask.json", prw.holding_merged_presses());
    hover(&mut harness, CART);
    harness
        .get_by_role_and_label(egui::Role::Link, "Delete branch \u{b7} 2 new commits")
        .click();
    harness.run_steps(6);
    harness.get_by_label("Delete feature/cart on GitHub?");
    harness.get_by_label("Pushed to it after the merge, deleted with it:");
    harness.get_by_label("a1b2c3d Fix the typo in the cart");
    harness.get_by_label("e4f5a6b Add a test for the cart");
    assert!(presses(&seen).is_empty(), "asked, nothing sent");
    harness.get_by_label("Cancel").click();
    harness.run_steps(6);
    assert!(harness
        .query_by_label("Delete feature/cart on GitHub?")
        .is_none());
    assert!(presses(&seen).is_empty(), "Cancel sends nothing");
}

#[test]
fn the_yes_sends_the_tip_its_question_was_made_from_after_a_read_with_a_newer_one() {
    let mut pushed = merged_world();
    let list = pushed.prs.as_mut().unwrap();
    let newer = "d4e5f6a".parse().ok();
    for row in &mut list.rows {
        row.branch_tip.clone_from(&newer);
    }
    for one in &mut list.bulk.as_mut().unwrap().prs {
        one.tip.clone_from(&newer);
    }
    let questions = [
        ("one", "Delete branch", "Delete branch"),
        (
            "bulk",
            "Delete merged branches\u{2026}",
            "Delete 3 branches",
        ),
    ];
    for (name, opens, yes) in questions {
        let (prw, seen) = Watching::new();
        let mut harness = reviews_window(
            &format!("merged-tip-{name}.json"),
            prw.holding_merged_presses(),
        );
        hover(&mut harness, BUMP);
        harness
            .get_by_role_and_label(egui::Role::Link, opens)
            .click();
        harness.run_steps(6);
        let merged = &mut harness.state_mut().state.merged;
        merged.set_answer(Some(pushed.clone()));
        harness.run_steps(6);
        harness
            .get_by_role_and_label(egui::Role::Button, yes)
            .click();
        harness.run_steps(6);
        let sent = match &presses(&seen)[..] {
            [MergedPress::Branch(one)] => one.clone(),
            [MergedPress::Branches(all)] => all[1].clone(),
            other => panic!("{name}: {other:?}"),
        };
        assert_eq!(sent, branch("web", 81, "c000081"), "{name}");
    }
}

#[test]
fn escape_answers_the_question_with_no() {
    let (prw, seen) = Watching::new();
    let mut harness = reviews_window("merged-ask-escape.json", prw.holding_merged_presses());
    hover(&mut harness, BUMP);
    harness
        .get_by_role_and_label(egui::Role::Link, "Delete branch")
        .click();
    harness.run_steps(6);
    harness.get_by_label("Delete feature/bump on GitHub?");
    harness.key_press(egui::Key::Escape);
    harness.run_steps(6);
    assert!(harness
        .query_by_label("Delete feature/bump on GitHub?")
        .is_none());
    assert_eq!(presses(&seen), []);
}

#[test]
fn the_yes_deletes_the_branch_once_and_the_line_reads_deleting_while_it_runs() {
    let (prw, seen) = Watching::new();
    let mut harness = reviews_window("merged-yes.json", prw.holding_merged_presses());
    hover(&mut harness, BUMP);
    harness
        .get_by_role_and_label(egui::Role::Link, "Delete branch")
        .click();
    harness.run_steps(6);
    harness
        .get_by_role_and_label(egui::Role::Button, "Delete branch")
        .click();
    harness.run_steps(6);
    assert_eq!(
        presses(&seen),
        [MergedPress::Branch(branch("web", 81, "c000081"))]
    );
    let deleting = harness.get_by_role_and_label(egui::Role::Link, "Deleting\u{2026}");
    assert!(
        deleting.accesskit_node().is_disabled(),
        "it cannot be pressed twice"
    );
    let send = seen.lock().unwrap().held_merged.remove(0);
    send.send(Err(
        "feature/bump not deleted: Protected branch (HTTP 422)".into()
    ))
    .unwrap();
    harness.run_steps(8);
    let why = "feature/bump not deleted: Protected branch (HTTP 422)";
    assert_eq!(not_deleted(&harness), [why, why], "the line and the toast");
    assert!(harness.query_by_label("Deleting\u{2026}").is_none());
}

const ON_BUMP: &str = "Not deleted: #170 is open on feature/bump; GitHub would close it";

fn not_deleted(harness: &Harness<'static, App>) -> Vec<String> {
    let mut said: Vec<String> = harness
        .query_all_by_label_contains("ot deleted:")
        .filter_map(|node| node.accesskit_node().value())
        .collect();
    said.sort_unstable();
    said
}

fn refused_for(number: u64, message: &str, why: &str) -> MergedPressed {
    MergedPressed {
        message: message.into(),
        refused: vec![MergedBranchResult {
            pr: pr("web", number),
            ok: false,
            message: why.into(),
        }],
    }
}

#[test]
fn delete_merged_branches_marks_only_the_line_whose_branch_was_kept() {
    let toast = format!("Deleted 2 of 3 merged branches on GitHub; {ON_BUMP}");
    let (prw, seen) = Watching::new();
    let prw = prw
        .merged_press_answers(vec![Ok(refused_for(81, &toast, ON_BUMP))])
        .merged_after_presses(vec![merged_world(), branch_gone(&["web#75", "web#70"])]);
    let mut harness = reviews_window("merged-bulk-part.json", prw);
    harness.get_by_label("1 more from yesterday").click();
    harness.run_steps(4);
    harness
        .get_by_role_and_label(egui::Role::Link, "Delete merged branches\u{2026}")
        .click();
    harness.run_steps(6);
    harness
        .get_by_role_and_label(egui::Role::Button, "Delete 3 branches")
        .click();
    harness.run_steps(8);
    assert_eq!(
        not_deleted(&harness),
        [toast.as_str(), ON_BUMP],
        "the toast and one line"
    );
    let deleting = |harness: &Harness<'static, App>| {
        harness
            .query_all_by_role_and_label(egui::Role::Link, "Deleting\u{2026}")
            .count()
    };
    assert_eq!(deleting(&harness), 3, "the heading, web#75 and web#70");
    read_again(&mut harness, &seen);
    assert_eq!(deleting(&harness), 0);
    harness.get_by_label(ON_BUMP);
    harness.get_by_role_and_label(egui::Role::Link, "Delete merged branches\u{2026}");
}

#[test]
fn a_refused_branch_line_goes_once_a_read_shows_the_branch_gone() {
    let why = "Not deleted: #170 is open on feature/cart; GitHub would close it";
    let (prw, seen) = Watching::new();
    let prw = prw
        .merged_press_answers(vec![Err(why.into())])
        .merged_after_presses(vec![merged_world(), branch_gone(&["web#75"])]);
    let mut harness = reviews_window("merged-refused-gone.json", prw);
    hover(&mut harness, CART);
    harness
        .get_by_role_and_label(egui::Role::Link, "Delete branch \u{b7} 2 new commits")
        .click();
    harness.run_steps(6);
    harness
        .get_by_role_and_label(egui::Role::Button, "Delete branch")
        .click();
    harness.run_steps(8);
    let theirs = "feature/bump not deleted: Protected branch (HTTP 422)";
    assert_eq!(
        not_deleted(&harness),
        [why, why, theirs],
        "the line, the toast and the line of another"
    );
    read_again(&mut harness, &seen);
    harness.get_by_label("web #75 \u{b7} by sam \u{b7} 14:41 \u{b7} branch deleted");
    assert_eq!(
        not_deleted(&harness),
        [why, theirs],
        "only the toast is left"
    );
}

#[test]
fn clear_all_brings_back_only_the_line_that_was_refused() {
    let why = "web#75 is not a merged PR on this page";
    let toast = format!("Removed 4 of 5 from this page; nothing changed on GitHub; {why}");
    let (prw, _) = Watching::new();
    let prw = prw
        .merged_press_answers(vec![Ok(refused_for(75, &toast, why))])
        .merged_after_presses(vec![merged_world()]);
    let mut harness = reviews_window("merged-clear-part.json", prw);
    harness
        .get_by_role_and_label(egui::Role::Link, "Clear all")
        .click();
    harness.run_steps(8);
    harness.get_by_label(&toast);
    harness.get_by_label(CART);
    harness.get_by_label(&format!("Not cleared: {why}"));
    for title in [PRICE, GONE, BUMP] {
        assert!(!shown(&harness, title), "{title}");
    }
}

#[test]
fn delete_merged_branches_asks_once_with_what_it_deletes_and_what_it_keeps() {
    let (prw, seen) = Watching::new();
    let mut harness = reviews_window("merged-bulk.json", prw.holding_merged_presses());
    harness
        .get_by_role_and_label(egui::Role::Link, "Delete merged branches\u{2026}")
        .click();
    harness.run_steps(6);
    harness.get_by_label("Delete 3 merged branches on GitHub?");
    harness.get_by_label("feature/cart (2 new commits) \u{b7} feature/bump \u{b7} feature/column");
    harness.get_by_label("Kept: feature/price, an open PR is on it.");
    assert_eq!(presses(&seen), []);
    harness.get_by_label("Cancel").click();
    harness.run_steps(6);
    assert!(presses(&seen).is_empty(), "Cancel sends nothing");

    harness
        .get_by_role_and_label(egui::Role::Link, "Delete merged branches\u{2026}")
        .click();
    harness.run_steps(6);
    harness
        .get_by_role_and_label(egui::Role::Button, "Delete 3 branches")
        .click();
    harness.run_steps(6);
    assert_eq!(
        presses(&seen),
        [MergedPress::Branches(vec![
            branch("web", 75, "a1b2c3d"),
            branch("web", 81, "c000081"),
            branch("web", 70, "c000070")
        ])],
        "one PR for each branch"
    );
    let running: Vec<_> = harness
        .query_all_by_role_and_label(egui::Role::Link, "Deleting\u{2026}")
        .collect();
    assert!(running.len() >= 2, "{}", running.len());
    assert!(running
        .iter()
        .all(|node| node.accesskit_node().is_disabled()));
    assert!(harness
        .query_by_label("Delete merged branches\u{2026}")
        .is_none());
}

#[test]
fn a_list_with_no_branch_to_delete_has_no_bulk_button() {
    let (prw, _) = Watching::new();
    let mut world = merged_world();
    world.prs.as_mut().unwrap().bulk = None;
    let harness = reviews_window("merged-no-bulk.json", prw.merged_answers(vec![Ok(world)]));
    assert!(harness
        .query_by_label_contains("Delete merged branches")
        .is_none());
}

#[test]
fn the_repo_picked_narrows_the_lists() {
    let (prw, seen) = Watching::new();
    let mut harness = reviews_window("merged-repo.json", prw);
    assert_eq!(seen.lock().unwrap().merged_reads.last(), Some(&None));
    harness.state_mut().state.repo_filter = Some("web".into());
    harness.run_steps(8);
    assert_eq!(
        seen.lock().unwrap().merged_reads.last(),
        Some(&Some("web".to_string())),
        "the lists are read again for the repo"
    );
}

#[test]
fn a_failed_read_keeps_the_lists() {
    let (prw, _) = Watching::new();
    let answers: Vec<Answer<MergedAnswer>> =
        vec![Ok(merged_world()), Err("prw serve is not running".into())];
    let mut harness = reviews_window("merged-failed.json", prw.merged_answers(answers));
    harness.state_mut().read_my_prs();
    harness.run_steps(8);
    harness.get_by_label(CART);
}

#[cfg(feature = "plus")]
#[test]
fn a_merged_line_lists_its_steps_and_a_tick_sends_it() {
    let (prw, seen) = Watching::new();
    let mut harness = mine_window("merged-hand.json", prw.holding_merged_presses());
    harness.get_by_role_and_label(egui::Role::Button, "#89 \u{b7} Left for you \u{b7} 3 steps");
    for step in [
        "Open the orders page",
        "Press Reload",
        "Check the totals match",
    ] {
        assert!(shown(&harness, step), "{step}");
    }
    harness.get_by_label("Press Reload").click();
    harness.run_steps(4);
    assert_eq!(
        presses(&seen),
        [MergedPress::Hand(
            pr("api", 89),
            "Press Reload".into(),
            true
        )]
    );
}

#[cfg(feature = "plus")]
#[test]
fn hand_steps_header_sits_under_its_pr_title_and_names_its_number() {
    let (prw, _) = Watching::new();
    let harness = mine_window("merged-hand-indent.json", prw);
    let title = harness.get_by_role_and_label(egui::Role::Label, "Fix the login");
    let hand =
        harness.get_by_role_and_label(egui::Role::Button, "#89 \u{b7} Left for you \u{b7} 3 steps");
    assert!(
        hand.rect().left() >= title.rect().left(),
        "hand {:?} sits left of title {:?}",
        hand.rect(),
        title.rect()
    );
}

#[cfg(feature = "plus")]
#[test]
fn merged_today_band_folds_from_its_caret_and_survives_reload() {
    let path = common::watching::fresh("merged-band-fold.json");
    let (prw, _) = Watching::new();
    let mut harness = common::watching::window_on(path.clone(), prw, egui::vec2(1400.0, 900.0));
    harness.run_steps(6);
    harness.get_by_role_and_label(egui::Role::Label, "Fix the export");
    harness.get_by_role_and_label(egui::Role::Button, "#89 \u{b7} Left for you \u{b7} 3 steps");
    harness.get_by_role_and_label(egui::Role::Link, "Clear all");
    harness.get_by_role_and_label(egui::Role::Link, "Delete merged branches\u{2026}");

    harness
        .get_by_role_and_label(egui::Role::Button, "Merged today")
        .click();
    harness.run_steps(4);
    harness.get_by_role_and_label(egui::Role::Heading, "Merged today 2");
    assert!(!shown(&harness, "Fix the export"));
    assert!(!shown(&harness, "Fix the login"));
    assert!(!shown(&harness, "#89 \u{b7} Left for you \u{b7} 3 steps"));
    assert!(!shown(&harness, "Clear all"));
    assert!(!shown(&harness, "Delete merged branches\u{2026}"));
    drop(harness);

    let (prw, _) = Watching::new();
    let mut harness = common::watching::window_on(path, prw, egui::vec2(1400.0, 900.0));
    harness.run_steps(6);
    harness.get_by_role_and_label(egui::Role::Heading, "Merged today 2");
    assert!(!shown(&harness, "Fix the export"));
    assert!(!shown(&harness, "Clear all"));

    harness
        .get_by_role_and_label(egui::Role::Button, "Merged today")
        .click();
    harness.run_steps(4);
    harness.get_by_role_and_label(egui::Role::Label, "Fix the export");
    harness.get_by_role_and_label(egui::Role::Button, "#89 \u{b7} Left for you \u{b7} 3 steps");
    harness.get_by_role_and_label(egui::Role::Link, "Clear all");
    harness.get_by_role_and_label(egui::Role::Link, "Delete merged branches\u{2026}");
}

#[cfg(feature = "plus")]
#[test]
fn narrow_merged_today_head_has_no_collisions_open_or_folded() {
    let (prw, _) = Watching::new();
    let mut harness =
        common::watching::window_sized("merged-narrow-head.json", prw, egui::vec2(520.0, 900.0));
    harness.state_mut().close_pane(Pane::List);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().focus_pane(Pane::Reviews);
    harness.run_steps(8);
    let frame = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(520.0, 900.0));
    prw_ui::collision::assert_no_collisions(&harness.ctx, &harness.output().shapes, frame);

    harness
        .get_by_role_and_label(egui::Role::Button, "Merged today")
        .click();
    harness.run_steps(4);
    prw_ui::collision::assert_no_collisions(&harness.ctx, &harness.output().shapes, frame);
}

#[test]
fn merged_heading_counts_older_rows_when_today_is_empty() {
    let mut world = merged_world();
    let prs = world.prs.as_mut().expect("prs list");
    prs.rows.clear();
    let older_count = prs.older.len();
    assert!(older_count > 0);
    let (prw, _) = Watching::new();
    let harness = reviews_window(
        "merged-older-count.json",
        prw.merged_answers(vec![Ok(world)]),
    );
    harness.get_by_role_and_label(egui::Role::Heading, &format!("Merged today {older_count}"));
}
