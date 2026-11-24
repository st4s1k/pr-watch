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

fn shown(harness: &Harness<'static, App>, pane: Pane) -> bool {
    harness.state().on_screen(pane)
}

fn press(harness: &mut Harness<'static, App>, name: &str) {
    harness
        .query_all_by_label_contains(name)
        .find(|node| node.accesskit_node().toggled().is_some())
        .unwrap_or_else(|| panic!("the icon bar's {name} button"))
        .click();
    harness.run_steps(4);
}

fn heading(harness: &Harness<'static, App>, name: &str) -> bool {
    harness.query_all_by_label_contains(name).any(|node| {
        node.accesskit_node().toggled().is_none()
            && node
                .accesskit_node()
                .label()
                .or_else(|| node.accesskit_node().value())
                .and_then(|label| label.strip_prefix(name).map(str::to_owned))
                .is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
    })
}

#[test]
fn my_prs_brings_its_view_back_when_an_overlay_is_shown() {
    let mut harness = open();
    harness.state_mut().focus_pane(Pane::Settings);
    harness.run_steps(4);
    assert!(shown(&harness, Pane::Settings));
    assert!(shown(&harness, Pane::List));
    harness.state_mut().close_pane(Pane::Settings);
    harness.run_steps(4);
    press(&mut harness, "My PRs");
    assert!(shown(&harness, Pane::List));
}

#[test]
fn the_sidebar_keeps_the_repos_list_whatever_the_icon_bar_opens() {
    let mut harness = open();
    harness.get_by_label("All repos");
    press(&mut harness, "My PRs");
    harness.get_by_label("All repos");
}

#[test]
fn the_top_bar_does_not_say_sample_data_or_pr_watch() {
    let harness = open();
    assert!(harness.query_by_label("Sample data").is_none());
    assert!(harness.query_by_label("PR Watch").is_none());
}

#[test]
fn activity_and_errors_buttons_sit_in_the_left_bottom_icon_bar() {
    let mut harness = open();
    for name in ["Activity", "Errors"] {
        let node = harness
            .query_all_by_label_contains(name)
            .find(|node| node.accesskit_node().toggled().is_some())
            .unwrap_or_else(|| panic!("the icon bar's {name} button"));
        assert!(node.rect().left() < 40.0);
    }
    assert!(!shown(&harness, Pane::Activity));
    press(&mut harness, "Activity");
    assert!(shown(&harness, Pane::Activity));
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
fn pr_reviews_is_first_then_my_prs_and_left_bottom_tools_sit_at_the_bottom() {
    let harness = open();
    let reviews = top_of(&harness, "PR reviews");
    let my_prs = top_of(&harness, "My PRs");
    let repos = top_of(&harness, "Repos");
    assert!(reviews < my_prs);
    assert!(my_prs < repos);
    if harness.state().state.jira_signed_in {
        assert!(my_prs < top_of(&harness, "My tickets"));
    }
    let bottom = harness.ctx.content_rect().bottom();
    let recent = top_of(&harness, "Recent");
    assert!(recent > bottom - 100.0);
}

#[test]
fn left_icon_click_switches_main_view_with_no_tab_strip() {
    let mut harness = open();
    assert!(shown(&harness, Pane::List));
    assert!(!shown(&harness, Pane::Reviews));
    assert!(heading(&harness, "My PRs"), "the view's own heading");
    assert!(!heading(&harness, "PR reviews"));

    press(&mut harness, "PR reviews");
    assert!(shown(&harness, Pane::Reviews));
    assert!(!shown(&harness, Pane::List));
    assert!(heading(&harness, "PR reviews"), "the view's own heading");

    press(&mut harness, "My PRs");
    assert!(shown(&harness, Pane::List));
    assert!(!shown(&harness, Pane::Reviews));
}

#[test]
fn right_icon_click_hides_and_shows_side_panel() {
    let mut harness = open();
    assert!(shown(&harness, Pane::Detail));

    press(&mut harness, "Detail");
    assert!(!shown(&harness, Pane::Detail));

    press(&mut harness, "Detail");
    assert!(shown(&harness, Pane::Detail));

    press(&mut harness, "Review queue");
    assert!(shown(&harness, Pane::Queue));
    assert!(!shown(&harness, Pane::Detail));
}

#[test]
fn second_repos_click_hides_and_third_shows_sidebar() {
    let mut harness = open();
    assert!(shown(&harness, Pane::Sidebar));
    harness.get_by_label("All repos");

    press(&mut harness, "Repos");
    assert!(!shown(&harness, Pane::Sidebar));
    assert!(harness.query_by_label("All repos").is_none());

    press(&mut harness, "Repos");
    assert!(shown(&harness, Pane::Sidebar));
    harness.get_by_label("All repos");
}
