use crate::common;
use common::pane_shown;

#[cfg(feature = "plus")]
use common::watching::words_of;
use common::watching::{fresh, window, window_on, Watching};
use eframe::egui::{epaint::Shape, pos2, vec2, Pos2, Rect};
use egui_kittest::{
    kittest::{NodeT, Queryable},
    Harness,
};
use prw_ui::theme::{self, Tone};
use prw_window::app::App;
use prw_window::chatstate::ChatUse;
use prw_window::iconrails::IconRails;
use prw_window::mainview::MainView;
use prw_window::menuaction::MenuAction;
#[cfg(feature = "plus")]
use prw_window::myprs::MyPrs;
use prw_window::pane::Pane;
use prw_window::panel::PanelAnswer;
use prw_window::slot::Slot;
use prw_window::tool::Tool;

fn open() -> Harness<'static, App> {
    let (prw, _) = Watching::new();
    window("iconbar.json", prw)
}

const SAVED_WITH_REPOS_ON_THE_LEFT: &str = r#"{
    "view": "MyPrs",
    "left_top": {"tools": ["Repos"], "open": "Repos"},
    "right_top": {"tools": ["Detail", "ReviewQueue", "Chat"], "open": "Detail"},
    "left_bottom": {"tools": ["Sessions", "Logs", "Activity", "Errors", "Recent"], "open": null},
    "right_bottom": {"tools": [], "open": null}
}"#;

fn open_saved(saved: &str) -> Harness<'static, App> {
    let (prw, _) = Watching::new();
    let layout = fresh("saved-iconbar.json");
    std::fs::write(&layout, saved).unwrap();
    window_on(layout, prw, vec2(1400.0, 900.0))
}

fn assert_repos_is_first_on_the_right(harness: &Harness<'static, App>) {
    let repos = button_rect(harness, "Repos");
    let right = harness.ctx.content_rect().right();
    assert!(repos.right() > right - 40.0, "Repos is in the right bar");
    assert!(
        repos.bottom() <= button_rect(harness, "Detail").top(),
        "Repos sits above Detail"
    );
}

fn press(harness: &mut Harness<'static, App>, name: &str) {
    harness
        .query_all_by_label_contains(name)
        .find(|node| node.accesskit_node().toggled().is_some())
        .unwrap_or_else(|| panic!("the icon bar's {name} button"))
        .click();
    harness.run_steps(4);
}

#[cfg(feature = "plus")]
fn heading(harness: &Harness<'static, App>, name: &str) -> bool {
    harness.query_all_by_label_contains(name).any(|node| {
        node.accesskit_node().toggled().is_none()
            && words_of(&node)
                .strip_prefix(name)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
    })
}

#[cfg(feature = "plus")]
#[test]
fn my_prs_brings_its_view_back_when_an_overlay_is_shown() {
    let mut harness = open();
    harness.state_mut().focus_pane(Pane::Settings);
    harness.run_steps(4);
    assert!(pane_shown(&harness, Pane::Settings));
    assert!(pane_shown(&harness, Pane::List));
    harness.state_mut().close_pane(Pane::Settings);
    harness.run_steps(4);
    press(&mut harness, "My PRs");
    assert!(pane_shown(&harness, Pane::List));
}

#[test]
fn the_sidebar_keeps_the_repos_list_whatever_the_icon_bar_opens() {
    let mut harness = open();
    press(&mut harness, "Repos");
    harness.get_by_label("All repos");
    press(&mut harness, "PR reviews");
    harness.get_by_label("All repos");
    assert!(!pane_shown(&harness, Pane::Queue));
}

#[test]
fn the_top_bar_does_not_say_pr_watch() {
    let mut harness = open();
    harness.run_steps(4);
    harness.get_by_label("Check now");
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
    assert!(!pane_shown(&harness, Pane::Activity));
    press(&mut harness, "Activity");
    assert!(pane_shown(&harness, Pane::Activity));
}

#[cfg(feature = "plus")]
fn top_of(harness: &Harness<'static, App>, name: &str) -> f32 {
    harness
        .query_all_by_label(name)
        .find(|node| node.accesskit_node().toggled().is_some())
        .unwrap_or_else(|| panic!("the icon bar's {name} button"))
        .rect()
        .top()
}

#[cfg(feature = "plus")]
#[test]
fn pr_reviews_is_first_then_my_prs_and_left_bottom_tools_sit_at_the_bottom() {
    let harness = open();
    let reviews = top_of(&harness, "PR reviews");
    let my_prs = top_of(&harness, "My PRs");
    assert!(reviews < my_prs);
    if harness.state().state.jira_signed_in {
        assert!(my_prs < top_of(&harness, "My tickets"));
    }
    let bottom = harness.ctx.content_rect().bottom();
    let recent = top_of(&harness, "Recent");
    assert!(recent > bottom - 100.0);
}

#[cfg(feature = "plus")]
#[test]
fn left_icon_click_switches_main_view_with_no_tab_strip() {
    let mut harness = open();
    assert!(pane_shown(&harness, Pane::List));
    assert!(!pane_shown(&harness, Pane::Reviews));
    assert!(heading(&harness, "My PRs"), "the view's own heading");
    assert!(!heading(&harness, "PR reviews"));

    press(&mut harness, "PR reviews");
    assert!(pane_shown(&harness, Pane::Reviews));
    assert!(!pane_shown(&harness, Pane::List));
    assert!(heading(&harness, "PR reviews"), "the view's own heading");

    press(&mut harness, "My PRs");
    assert!(pane_shown(&harness, Pane::List));
    assert!(!pane_shown(&harness, Pane::Reviews));
}

#[test]
fn right_icon_click_hides_and_shows_side_panel() {
    let mut harness = open();
    assert!(!pane_shown(&harness, Pane::Detail));

    press(&mut harness, "Detail");
    assert!(pane_shown(&harness, Pane::Detail));

    press(&mut harness, "Detail");
    assert!(!pane_shown(&harness, Pane::Detail));

    press(&mut harness, "Detail");
    assert!(pane_shown(&harness, Pane::Detail));

    press(&mut harness, "Review queue");
    assert!(pane_shown(&harness, Pane::Queue));
    assert!(!pane_shown(&harness, Pane::Detail));
}

#[test]
fn second_repos_click_hides_and_third_shows_sidebar() {
    let mut harness = open();
    press(&mut harness, "Repos");
    assert!(pane_shown(&harness, Pane::Sidebar));
    harness.get_by_label("All repos");

    press(&mut harness, "Repos");
    assert!(!pane_shown(&harness, Pane::Sidebar));
    assert!(harness.query_by_label("All repos").is_none());

    press(&mut harness, "Repos");
    assert!(pane_shown(&harness, Pane::Sidebar));
    harness.get_by_label("All repos");
}

#[test]
fn a_fresh_layout_draws_repos_first_in_the_right_icon_bar() {
    assert_repos_is_first_on_the_right(&open());
}

#[test]
fn a_saved_layout_keeps_repos_in_the_left_icon_bar() {
    let harness = open_saved(SAVED_WITH_REPOS_ON_THE_LEFT);
    assert!(button_rect(&harness, "Repos").left() < 40.0);
    assert!(pane_shown(&harness, Pane::Sidebar));
}

#[test]
fn repos_swaps_the_views_panel_out_and_detail_swaps_it_back() {
    let mut harness = open();
    assert!(!pane_shown(&harness, Pane::Detail));
    assert!(!pane_shown(&harness, Pane::Sidebar));
    assert!(harness.query_by_label("All repos").is_none());

    press(&mut harness, "Detail");
    assert!(pane_shown(&harness, Pane::Detail));

    press(&mut harness, "Repos");
    assert!(pane_shown(&harness, Pane::Sidebar));
    assert!(!pane_shown(&harness, Pane::Detail));

    press(&mut harness, "Detail");
    assert!(pane_shown(&harness, Pane::Detail));
    assert!(!pane_shown(&harness, Pane::Sidebar));
}

#[test]
fn reset_layout_moves_repos_back_to_the_right_icon_bar() {
    for slot in [Slot::LeftTop, Slot::LeftBottom, Slot::RightBottom] {
        let mut harness = open();
        harness.state_mut().frame.move_tool(Tool::Repos, slot, 0);
        harness.run_steps(4);
        harness.state_mut().menu_action(MenuAction::ResetLayout);
        harness.run_steps(4);
        assert_repos_is_first_on_the_right(&harness);
        assert!(!pane_shown(&harness, Pane::Sidebar), "{slot:?}");
    }
}

fn button_rect(harness: &Harness<'static, App>, name: &str) -> eframe::egui::Rect {
    harness
        .query_all_by_label_contains(name)
        .find(|node| node.accesskit_node().toggled().is_some())
        .unwrap_or_else(|| panic!("the icon bar's {name} button"))
        .rect()
}

fn drag(harness: &mut Harness<'static, App>, from: Pos2, to: Pos2) {
    harness.hover_at(from);
    harness.step();
    harness.drag_at(from);
    harness.step();
    harness.hover_at(from + (to - from) * 0.5);
    harness.step();
    harness.hover_at(to);
    harness.step();
    harness.step();
}

fn moves(harness: &Harness<'static, App>) -> bool {
    harness
        .query_all_by_label_contains("Move to")
        .next()
        .is_some()
}

#[test]
fn a_dragged_tool_button_names_its_place_and_lands_there() {
    let rows = [
        ("Sessions", "Move to Right Top", Slot::RightTop),
        ("Repos", "Move to Bottom Right", Slot::RightBottom),
        ("Detail", "Move to Bottom Left", Slot::LeftBottom),
        ("Logs", "Move to Left Top", Slot::LeftTop),
    ];
    for (name, words, slot) in rows {
        let mut harness = open();
        let from = button_rect(&harness, name).center();
        let to = match slot {
            Slot::RightTop => pos2(1380.0, 100.0),
            Slot::RightBottom => pos2(1380.0, 800.0),
            Slot::LeftBottom => pos2(20.0, 800.0),
            Slot::LeftTop => pos2(20.0, 250.0),
        };
        drag(&mut harness, from, to);
        harness.get_by_label(words);
        harness.drop_at(to);
        harness.run_steps(4);
        let tool = [Tool::Sessions, Tool::Repos, Tool::Detail, Tool::Logs]
            .into_iter()
            .find(|tool| tool.pane().title() == name)
            .unwrap();
        assert_eq!(harness.state().frame.slot_of(tool), Some(slot), "{name}");
    }
}

fn one_button() -> f32 {
    theme::TOOL_BUTTON + theme::ICON_BAR_GAP
}

fn dashes_in(harness: &Harness<'static, App>, spot: Rect) -> usize {
    let blue = theme::tokens(&harness.ctx).blue;
    harness
        .output()
        .shapes
        .iter()
        .filter(|clipped| match &clipped.shape {
            Shape::LineSegment { points, stroke } => {
                stroke.color == blue && points.iter().all(|p| spot.expand(1.0).contains(*p))
            }
            _ => false,
        })
        .count()
}

fn between(harness: &Harness<'static, App>, above: &str, below: &str) -> Pos2 {
    let above = button_rect(harness, above);
    let below = button_rect(harness, below);
    pos2(above.center().x, f32::midpoint(above.bottom(), below.top()))
}

#[test]
fn a_dragged_button_opens_a_dashed_gap_where_it_lands() {
    let mut harness = open();
    let kept = ["Repos", "Detail", "Review queue", "Chat"];
    let before = kept.map(|name| button_rect(&harness, name));
    let from = button_rect(&harness, "Sessions").center();
    let to = between(&harness, "Detail", "Review queue");
    drag(&mut harness, from, to);
    harness.run_steps(4);

    let after = kept.map(|name| button_rect(&harness, name));
    assert_eq!(after[..2], before[..2], "the buttons before the spot stay");
    for at in 2..4 {
        assert_eq!(after[at].top(), before[at].top() + one_button());
    }
    assert!(
        harness
            .query_all_by_label_contains("Sessions")
            .all(|node| node.accesskit_node().toggled().is_none()),
        "the held button left its old place"
    );
    assert!(dashes_in(&harness, before[2]) > 8, "a dashed outline");

    harness.drop_at(to);
    harness.run_steps(4);
    let tools = &harness.state().frame.right_top.tools;
    let app_tools: Vec<Tool> = tools.iter().copied().filter(|t| !t.is_dev()).collect();
    assert_eq!(
        app_tools[..4],
        [Tool::Repos, Tool::Detail, Tool::Sessions, Tool::ReviewQueue]
    );
    assert_eq!(button_rect(&harness, "Sessions"), before[2]);
    assert_eq!(dashes_in(&harness, before[2]), 0);
}

#[test]
fn a_bottom_group_opens_its_gap_and_the_drop_keeps_that_order() {
    let mut harness = open();
    let sessions = button_rect(&harness, "Sessions");
    let from = button_rect(&harness, "Recent").center();
    let to = between(&harness, "Sessions", "Logs");
    drag(&mut harness, from, to);
    harness.run_steps(4);
    assert_eq!(
        button_rect(&harness, "Sessions").top(),
        sessions.top(),
        "the gap takes the room the held button left"
    );
    let logs = button_rect(&harness, "Logs");
    let spot = Rect::from_min_max(
        pos2(logs.left(), logs.top() - one_button()),
        pos2(logs.right(), logs.top() - theme::ICON_BAR_GAP),
    );
    assert!(dashes_in(&harness, spot) > 8, "the gap is above Logs");
    harness.drop_at(to);
    harness.run_steps(4);
    assert_eq!(
        harness.state().frame.left_bottom.tools[..3],
        [Tool::Sessions, Tool::Recent, Tool::Logs]
    );
}

#[test]
fn the_gap_follows_the_pointer_and_closes_when_it_leaves_the_bars() {
    let mut harness = open();
    let chat = button_rect(&harness, "Chat").top();
    let queue = button_rect(&harness, "Review queue").top();
    let from = button_rect(&harness, "Sessions").center();
    let to = between(&harness, "Detail", "Review queue");
    drag(&mut harness, from, to);
    harness.run_steps(4);
    let lower = pos2(to.x, button_rect(&harness, "Review queue").center().y + 2.0);
    harness.hover_at(lower);
    harness.run_steps(4);
    assert_eq!(button_rect(&harness, "Review queue").top(), queue);
    assert_eq!(button_rect(&harness, "Chat").top(), chat + one_button());

    harness.hover_at(pos2(700.0, 450.0));
    harness.run_steps(4);
    assert_eq!(button_rect(&harness, "Chat").top(), chat);
}

#[test]
fn the_buttons_glide_to_the_gap() {
    let mut harness = open();
    let chat = button_rect(&harness, "Chat").top();
    let from = button_rect(&harness, "Sessions").center();
    let to = between(&harness, "Detail", "Review queue");
    drag(&mut harness, from, to);
    harness.run_steps(4);
    harness.hover_at(pos2(700.0, 450.0));
    let now = harness.ctx.input(|i| i.time);
    for frame in 1..=3 {
        harness.input_mut().time = Some(now + f64::from(frame) * 0.02);
        harness.step();
    }
    let midway = button_rect(&harness, "Chat").top();
    assert!(
        midway > chat && midway < chat + one_button(),
        "Chat is on its way, at {midway}"
    );
}

#[test]
fn a_moved_tool_opens_its_panel_on_its_new_side() {
    let mut harness = open();
    let from = button_rect(&harness, "Sessions").center();
    let to = pos2(1380.0, 100.0);
    drag(&mut harness, from, to);
    harness.drop_at(to);
    harness.run_steps(4);
    press(&mut harness, "Sessions");
    let sessions = harness
        .state()
        .pane_rect(Pane::Sessions)
        .expect("Sessions is open");
    assert!(sessions.center().x > 700.0, "Sessions opens on the right");
    assert!(!pane_shown(&harness, Pane::Detail), "one panel to a place");
}

#[test]
fn a_tool_button_released_outside_the_icon_bars_stays_where_it_was() {
    let mut harness = open();
    let from = button_rect(&harness, "Sessions").center();
    let to = pos2(700.0, 450.0);
    drag(&mut harness, from, to);
    assert!(!moves(&harness));
    harness.drop_at(to);
    harness.run_steps(4);
    assert_eq!(
        harness.state().frame.slot_of(Tool::Sessions),
        Some(Slot::LeftBottom)
    );
    assert!(!pane_shown(&harness, Pane::Sessions));
}

#[cfg(feature = "plus")]
#[test]
fn a_view_button_does_not_drag() {
    let mut harness = open();
    let before = harness.state().frame.clone();
    let from = button_rect(&harness, "My PRs").center();
    let to = pos2(1380.0, 100.0);
    drag(&mut harness, from, to);
    assert!(!moves(&harness));
    harness.drop_at(to);
    harness.run_steps(4);
    assert_eq!(harness.state().frame, before);
}

#[test]
fn drag_picture() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let mut harness = open();
    let from = button_rect(&harness, "Sessions").center();
    drag(&mut harness, from, pos2(1380.0, 100.0));
    harness.run_steps(4);
    harness
        .render()
        .expect("draw the window")
        .save(std::path::Path::new(&folder).join("drag-right-top.png"))
        .unwrap();
}

#[test]
fn a_tool_button_dragged_with_another_mouse_button_does_not_move() {
    use eframe::egui::{Event, Modifiers, PointerButton};
    let mut harness = open();
    let from = button_rect(&harness, "Sessions").center();
    let to = pos2(1380.0, 100.0);
    let press = |pos: Pos2, pressed: bool| Event::PointerButton {
        pos,
        button: PointerButton::Secondary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    harness.hover_at(from);
    harness.step();
    harness.event(press(from, true));
    harness.step();
    harness.event(Event::PointerMoved(to));
    harness.event(press(to, false));
    harness.step();
    harness.run_steps(4);
    assert_eq!(
        harness.state().frame.slot_of(Tool::Sessions),
        Some(Slot::LeftBottom)
    );
}

fn painted_on(harness: &Harness<'static, App>, name: &str) -> Vec<String> {
    let button = button_rect(harness, name).expand(8.0);
    harness
        .output()
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            Shape::Text(text) if button.contains_rect(text.visual_bounding_rect()) => {
                Some(text.galley.text().to_owned())
            }
            _ => None,
        })
        .collect()
}

#[test]
fn the_repos_button_has_no_badge() {
    let mut harness = open();
    assert_eq!(painted_on(&harness, "Repos"), Vec::<String>::new());
    harness
        .get_by_role_and_label(eframe::egui::Role::Button, "Show labels")
        .click();
    harness.run_steps(4);
    assert_eq!(painted_on(&harness, "Repos"), vec!["Repos".to_string()]);
    harness
        .get_all_by_role_and_label(eframe::egui::Role::Button, "Hide labels")
        .next_back()
        .unwrap()
        .click();
    harness.run_steps(4);
    assert_eq!(painted_on(&harness, "Repos"), Vec::<String>::new());
}

#[cfg(feature = "plus")]
#[test]
fn standard_build_has_no_dev_tools_switch_lanes_or_dev_separators() {
    let harness = open();
    assert!(harness.query_by_label("Lanes").is_none());
    assert!(harness.query_by_label("UI kit").is_none());
    assert!(harness.query_by_label("Dev tools").is_none());
    assert!(
        harness.state().frame.right_bottom.tools.is_empty(),
        "standard build has no dev tools"
    );
    let my_prs = button_rect(&harness, "My PRs");
    let repos = button_rect(&harness, "Repos");
    let left_bar = Rect::from_min_max(
        pos2(my_prs.left() - 40.0, my_prs.top()),
        pos2(my_prs.right() + 40.0, my_prs.bottom() + 400.0),
    );
    let right_bar = Rect::from_min_max(
        pos2(repos.left() - 40.0, repos.top()),
        pos2(repos.right() + 40.0, repos.bottom() + 400.0),
    );
    let has_separator = |bar: eframe::egui::Rect| {
        harness
            .output()
            .shapes
            .iter()
            .any(|clipped| match &clipped.shape {
                Shape::LineSegment { points, .. } => {
                    (points[0].y - points[1].y).abs() < 1.0
                        && bar.contains(points[0])
                        && bar.contains(points[1])
                }
                _ => false,
            })
    };
    assert!(!has_separator(right_bar), "no separator in right stripe");
    assert!(!has_separator(left_bar), "no separator in left stripe");
}

#[cfg(feature = "plus")]
#[test]
fn hide_labels_renders_quiet_chrome_with_24px_hit_target_and_hairline() {
    let harness = open();
    let t = theme::tokens(&harness.ctx);
    let hide = harness
        .get_by_role_and_label(eframe::egui::Role::Button, "Hide labels")
        .rect();
    assert!(
        (hide.height() - 24.0).abs() < 0.01,
        "Hide labels hit rect height must be 24 px, got {}",
        hide.height()
    );
    let text_shape = harness
        .output()
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            Shape::Text(text) if text.galley.text() == "Hide labels" => Some(text),
            _ => None,
        })
        .expect("Hide labels text painted");
    let section = &text_shape.galley.job.sections[0];
    assert!(
        (section.format.font_id.size - theme::MAP_SMALL).abs() < 0.01,
        "Hide labels text size must be 11.5 px, got {}",
        section.format.font_id.size
    );
    let ink = if section.format.color == eframe::egui::Color32::PLACEHOLDER {
        text_shape
            .override_text_color
            .unwrap_or(eframe::egui::Color32::TRANSPARENT)
    } else {
        section.format.color
    };
    assert_eq!(ink, t.muted, "Hide labels uses muted ink at rest");

    let reviews = button_rect(&harness, "PR reviews");
    let left_gap = Rect::from_min_max(
        pos2(hide.left() - 2.0, hide.bottom()),
        pos2(hide.right() + 2.0, reviews.top()),
    );
    let has_hairline = |zone: Rect| {
        harness
            .output()
            .shapes
            .iter()
            .any(|clipped| match &clipped.shape {
                Shape::LineSegment { points, .. } => {
                    (points[0].y - points[1].y).abs() < 1.0
                        && zone.contains(points[0])
                        && zone.contains(points[1])
                }
                _ => false,
            })
    };
    assert!(
        has_hairline(left_gap),
        "left rail must draw hairline separator between Hide labels ({hide:?}) and PR reviews ({reviews:?})"
    );

    let show = harness
        .get_by_role_and_label(eframe::egui::Role::Button, "Show labels")
        .rect();
    assert!(
        (show.height() - 24.0).abs() < 0.01,
        "Show labels hit rect height must be 24 px, got {}",
        show.height()
    );
    let repos = button_rect(&harness, "Repos");
    let right_gap = Rect::from_min_max(
        pos2(show.left() - 2.0, show.bottom()),
        pos2(show.right() + 2.0, repos.top()),
    );
    assert!(
        has_hairline(right_gap),
        "right rail must draw hairline separator between Show labels ({show:?}) and Repos ({repos:?})"
    );
}

#[cfg(feature = "plus")]
#[test]
fn standard_edition_has_no_dev_badges() {
    assert!(Tool::ALL.iter().all(|tool| !tool.is_dev()));
    assert_eq!(
        MainView::shown(true, true),
        &[MainView::Reviews, MainView::MyPrs, MainView::MyTickets]
    );
    let harness = open();
    let app = harness.state();
    for tool in Tool::ALL {
        if matches!(tool, Tool::Sessions | Tool::Errors) {
            continue;
        }
        let (label, badge) = IconRails::tool_label_and_badge_of(app, tool);
        assert_eq!(label, tool.pane().title(), "{tool:?}");
        assert_eq!(badge, None, "{tool:?}");
    }
    for view in [MainView::Reviews, MainView::MyPrs] {
        let (label, badge) = IconRails::view_label_and_badge_of(app, view);
        assert_eq!(label, view.pane().title(), "{view:?}");
        assert_eq!(badge, None, "{view:?}");
    }
}

#[cfg(feature = "plus")]
#[test]
fn stripe_labels_show_by_default_fold_independently_and_persist() {
    let file = fresh("stripe-labels.json");
    let (prw, _) = Watching::new();
    let mut harness = window_on(file.clone(), prw, vec2(1400.0, 900.0));

    assert_eq!(
        harness
            .get_all_by_role_and_label(eframe::egui::Role::Button, "Hide labels")
            .count(),
        1,
        "left stripe starts with Hide labels"
    );
    assert_eq!(
        harness
            .get_all_by_role_and_label(eframe::egui::Role::Button, "Show labels")
            .count(),
        1,
        "right stripe starts icon-only with Show labels"
    );
    assert_eq!(
        painted_on(&harness, "My PRs"),
        vec!["My PRs".to_string()],
        "My PRs label is painted by default"
    );
    assert_eq!(
        painted_on(&harness, "Repos"),
        Vec::<String>::new(),
        "right rail starts icon-only"
    );

    harness
        .get_by_role_and_label(eframe::egui::Role::Button, "Hide labels")
        .click();
    harness.run_steps(4);

    assert_eq!(
        painted_on(&harness, "My PRs"),
        Vec::<String>::new(),
        "My PRs label is hidden after folding left stripe"
    );
    let show_btn = harness
        .get_all_by_role_and_label(eframe::egui::Role::Button, "Show labels")
        .min_by(|a, b| a.rect().left().total_cmp(&b.rect().left()))
        .unwrap();
    show_btn.hover();
    harness.run_steps(4);
    assert!(
        harness
            .query_all_by_label("Show labels")
            .any(|node| node.accesskit_node().role() != eframe::egui::Role::Button),
        "hover text Show labels appears"
    );
    assert_eq!(
        harness
            .get_all_by_role_and_label(eframe::egui::Role::Button, "Show labels")
            .count(),
        2,
        "both stripes now show Show labels"
    );

    let right_show = harness
        .get_all_by_role_and_label(eframe::egui::Role::Button, "Show labels")
        .max_by(|a, b| a.rect().left().total_cmp(&b.rect().left()))
        .unwrap();
    right_show.click();
    harness.run_steps(4);
    assert_eq!(
        painted_on(&harness, "Repos"),
        vec!["Repos".to_string()],
        "right rail shows labels after click"
    );

    let (prw2, _) = Watching::new();
    let again = window_on(file, prw2, vec2(1400.0, 900.0));
    assert_eq!(
        painted_on(&again, "My PRs"),
        Vec::<String>::new(),
        "left stripe remains folded after reload"
    );
    assert_eq!(
        painted_on(&again, "Repos"),
        vec!["Repos".to_string()],
        "right stripe remains open after reload"
    );
}

#[cfg(feature = "plus")]
#[test]
fn standard_tabs_keep_plain_stripe_labels_when_badged() {
    use prw_window::tickets::Tickets;

    let mut harness = open();
    harness.state_mut().state.jira_signed_in = true;
    harness.state_mut().state.tickets.answer = Some(Tickets {
        waiting: 2,
        ..Tickets::default()
    });
    harness.run_steps(4);

    let (sessions_name, sessions_badge) =
        IconRails::tool_label_and_badge_of(harness.state(), Tool::Sessions);
    assert!(sessions_badge.is_some());
    assert_ne!(sessions_name, "Sessions");
    let sessions_painted = painted_on(&harness, "Sessions");
    assert!(
        sessions_painted.iter().any(|t| t == "Sessions"),
        "expected plain Sessions label, got {sessions_painted:?}"
    );
    assert!(
        !sessions_painted.iter().any(|t| t == sessions_name.as_ref()),
        "standard Sessions tab should not paint count label {sessions_name:?}"
    );

    let (errors_name, errors_badge) =
        IconRails::tool_label_and_badge_of(harness.state(), Tool::Errors);
    assert!(errors_badge.is_some());
    assert_ne!(errors_name, "Errors");
    let errors_painted = painted_on(&harness, "Errors");
    assert!(
        errors_painted.iter().any(|t| t == "Errors"),
        "expected plain Errors label, got {errors_painted:?}"
    );
    assert!(
        !errors_painted.iter().any(|t| t == errors_name.as_ref()),
        "standard Errors tab should not paint count label {errors_name:?}"
    );

    let (tickets_name, tickets_badge) =
        IconRails::view_label_and_badge_of(harness.state(), MainView::MyTickets);
    assert!(tickets_badge.is_some());
    assert_eq!(tickets_name, "My tickets: 2 waiting");
    let tickets_painted = painted_on(&harness, "My tickets");
    assert!(
        tickets_painted.iter().any(|t| t == "My tickets"),
        "expected plain My tickets label, got {tickets_painted:?}"
    );
    assert!(
        !tickets_painted.iter().any(|t| t == tickets_name.as_ref()),
        "standard My tickets tab should not paint count label {tickets_name:?}"
    );
}

#[test]
fn standard_edition_pictures() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let dir = std::path::Path::new(&folder);
    std::fs::create_dir_all(dir).unwrap();
    for (suffix, dark) in [("dark", true), ("light", false)] {
        let mut harness = open();
        let look = prw_window::appearance::Appearance {
            mode: if dark {
                prw_ui::themes::Mode::Dark
            } else {
                prw_ui::themes::Mode::Light
            },
            ..prw_window::appearance::Appearance::default()
        };
        harness.state_mut().keep_look(look.clone());
        prw_ui::theme::install(&harness.ctx, look.shown(None).palette);
        harness.run_steps(6);
        harness
            .render()
            .expect("render standard open")
            .save(dir.join(format!("standard-open-after-{suffix}.png")))
            .unwrap();

        harness.state_mut().frame.left_labels = false;
        harness.state_mut().frame.right_labels = false;
        harness.run_steps(6);
        harness
            .render()
            .expect("render standard folded")
            .save(dir.join(format!("standard-folded-after-{suffix}.png")))
            .unwrap();
    }
}

#[test]
fn every_tool_has_its_own_icon() {
    let mut collisions = Vec::new();
    for (i, &first) in Tool::ALL.iter().enumerate() {
        for &second in &Tool::ALL[i + 1..] {
            if first.is_dev() == second.is_dev() && first.icon() == second.icon() {
                collisions.push(format!("{first:?} and {second:?} share {:?}", first.icon()));
            }
        }
    }
    assert!(
        collisions.is_empty(),
        "tool icon collisions:\n{}",
        collisions.join("\n")
    );
}

fn badge_of(app: &App, view: MainView) -> Option<(String, Tone)> {
    IconRails::view_label_and_badge_of(app, view).1
}

#[test]
fn the_pr_reviews_button_counts_the_prs_that_wait_on_you() {
    let mut harness = open();
    harness.state_mut().state.panel.answer = Some(PanelAnswer {
        your_turn: 3,
        ..PanelAnswer::default()
    });
    harness.run_steps(4);
    harness.get_by_label("PR reviews: 3 waiting");
    assert_eq!(
        badge_of(harness.state_mut(), MainView::Reviews),
        Some(("3".to_string(), Tone::Amber))
    );

    harness.state_mut().state.panel.answer = Some(PanelAnswer::default());
    harness.run_steps(4);
    assert_eq!(badge_of(harness.state_mut(), MainView::Reviews), None);
}

#[cfg(feature = "plus")]
#[test]
fn the_my_prs_button_counts_what_its_head_says_needs_you() {
    let mut harness = open();
    let world =
        serde_json::from_str::<MyPrs>(include_str!("worlds/my-prs.json")).expect("a valid world");
    harness.state_mut().state.my_prs = Some(world);
    harness.run_steps(4);
    harness.get_by_label("My PRs: 2 waiting");
    assert_eq!(
        badge_of(harness.state_mut(), MainView::MyPrs),
        Some(("2".to_string(), Tone::Amber))
    );

    let calm = r#"{"band": {"counts": [{"count": 1, "word": "stopped", "strong": false}]}}"#;
    harness.state_mut().state.my_prs = Some(serde_json::from_str::<MyPrs>(calm).expect("parses"));
    harness.run_steps(4);
    assert_eq!(badge_of(harness.state_mut(), MainView::MyPrs), None);
}

#[test]
fn the_top_bar_has_no_ask_and_a_clean_chat_still_opens_from_the_side_bar() {
    let mut harness = open();
    assert!(harness.query_by_label("Ask").is_none());
    press(&mut harness, "Chat");
    harness.get_by_label("New chat").click();
    harness.run_steps(4);
    let chats = &harness.state().state.chats;
    assert!(chats
        .current()
        .and_then(|chat| chat.using.as_ref())
        .is_some_and(ChatUse::is_clean));
}
