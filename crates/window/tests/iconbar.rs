// The icon bar holds the main features only: Repos keeps the sidebar, and My PRs and My tickets open their pane as a tab of the main
// group, or bring it to the front when it is open. Activity and Errors are the status bar's. The top bar says nothing of sample data in a normal start. Drawn headless
// by egui_kittest over a `prw` that answers every read with the world.
mod common;

use common::watching::{window, Watching};
use egui_kittest::{
    kittest::{NodeT, Queryable},
    Harness,
};
use prw_window::app::App;
use prw_window::pane::Pane;

fn open() -> Harness<'static, App> {
    let (prw, _) = Watching::new();
    window("iconbar.json", prw)
}

/// Whether `pane` is a tab in the tree.
fn shown(harness: &Harness<'static, App>, pane: Pane) -> bool {
    harness.state().tree.tiles.find_pane(&pane).is_some()
}

/// Whether `pane` is the tab in front of its group.
fn in_front(harness: &Harness<'static, App>, pane: Pane) -> bool {
    let tree = &harness.state().tree;
    tree.tiles
        .find_pane(&pane)
        .is_some_and(|id| tree.active_tiles().contains(&id))
}

/// The icon bar's button of that name: the only one of the name that says whether it is picked.
fn press(harness: &mut Harness<'static, App>, name: &str) {
    harness
        .query_all_by_label_contains(name)
        .find(|node| node.accesskit_node().toggled().is_some())
        .unwrap_or_else(|| panic!("the icon bar's {name} button"))
        .click();
    harness.run_steps(4);
}

#[test]
fn my_prs_brings_its_tab_to_the_front_when_another_is_in_front() {
    let mut harness = open();
    harness.state_mut().focus_pane(Pane::Errors);
    harness.run_steps(4);
    assert!(in_front(&harness, Pane::Errors));
    assert!(!in_front(&harness, Pane::List));
    press(&mut harness, "My PRs");
    assert!(
        in_front(&harness, Pane::List),
        "the second click focuses it"
    );
}

#[test]
fn the_sidebar_keeps_the_repos_list_whatever_the_icon_bar_opens() {
    let mut harness = open();
    harness.get_by_label("All repos");
    press(&mut harness, "My PRs");
    harness.get_by_label("All repos");
}

#[test]
fn the_top_bar_does_not_say_sample_data() {
    let harness = open();
    assert!(harness.query_by_label("Sample data").is_none());
}

#[test]
fn the_icon_bar_has_no_activity_or_errors_button() {
    let harness = open();
    for name in ["Activity", "Errors"] {
        assert!(
            harness.query_all_by_label_contains(name).all(|node| node
                .accesskit_node()
                .toggled()
                .is_none()
                || node.rect().left() > 40.0),
            "the icon bar has no {name} button; the status bar's item is the one place"
        );
    }
}

#[test]
fn the_status_bar_opens_the_activity_tab() {
    let mut harness = open();
    assert!(!shown(&harness, Pane::Activity));
    harness.get_by_label("Activity").click();
    harness.run_steps(4);
    assert!(in_front(&harness, Pane::Activity));
}

fn top_of(harness: &Harness<'static, App>, name: &str) -> f32 {
    harness
        .query_all_by_label(name)
        .find(|node| node.accesskit_node().toggled().is_some())
        .unwrap_or_else(|| panic!("the icon bar's {name} button"))
        .rect()
        .top()
}

#[test]
fn pr_reviews_is_first_then_my_prs_and_repos_is_pinned_to_the_bottom() {
    let harness = open();
    let reviews = top_of(&harness, "PR reviews");
    let my_prs = top_of(&harness, "My PRs");
    let repos = top_of(&harness, "Repos");
    assert!(reviews < my_prs, "PR reviews comes before My PRs");
    if harness.state().state.jira_signed_in {
        assert!(my_prs < top_of(&harness, "My tickets"));
    }
    let bottom = harness.ctx.content_rect().bottom();
    assert!(
        repos > bottom - 100.0,
        "Repos stands at the bottom edge, apart from the others: {repos} of {bottom}"
    );
}

#[test]
fn pr_reviews_opens_its_tab() {
    let mut harness = open();
    assert!(!shown(&harness, Pane::Reviews));
    press(&mut harness, "PR reviews");
    assert!(in_front(&harness, Pane::Reviews));
}
