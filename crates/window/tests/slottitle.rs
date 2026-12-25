use crate::common;

use common::watching::{window, Watching};
use egui_kittest::{
    kittest::{NodeT, Queryable},
    Harness,
};
use prw_window::app::App;
use prw_window::chatstate::ChatUse;
use prw_window::pane::Pane;
use prw_window::tool::Tool;

fn titles(harness: &Harness<'static, App>, words: &str) -> usize {
    harness
        .query_all_by_label(words)
        .filter(|node| node.accesskit_node().toggled().is_none())
        .count()
}

fn with_tool(tool: Tool) -> Harness<'static, App> {
    let (prw, _) = Watching::new();
    let mut harness = window("slottitle.json", prw);
    if !harness.state().on_screen(tool.pane()) {
        harness.state_mut().toggle_tool(tool);
    }
    harness.run_steps(8);
    assert!(harness.state().on_screen(tool.pane()), "{tool:?} is shown");
    harness
}

#[test]
fn every_tool_panel_has_its_title_once() {
    for tool in Tool::ALL {
        let harness = with_tool(tool);
        let title = tool.pane().title();
        assert_eq!(titles(&harness, title), 1, "{tool:?} shows {title} once");
    }
}

#[test]
fn an_open_chat_has_its_title_once_and_its_clear_button_in_the_same_row() {
    let mut harness = with_tool(Tool::Chat);
    harness.state_mut().open_chat(ChatUse::ticket("SHOP-8600"));
    harness.run_steps(10);
    let title = ChatUse::ticket("SHOP-8600").title;
    assert_eq!(titles(&harness, &title), 1, "the chat's title once");
    assert_eq!(titles(&harness, Pane::Chat.title()), 0);
    let clear = harness.get_by_label("Clear this chat").rect().center().y;
    let head = harness
        .query_all_by_label(&title)
        .find(|node| node.accesskit_node().toggled().is_none())
        .expect("the head's title")
        .rect()
        .center()
        .y;
    assert!((clear - head).abs() < 8.0, "Clear sits in the title row");
}

#[test]
fn the_refresh_icons_of_the_panes_sit_in_the_title_row() {
    for (tool, refresh) in [
        (Tool::ReviewQueue, "Refresh Review queue"),
        (Tool::Usage, "Refresh Usage"),
        (Tool::Sessions, "Refresh Sessions"),
        (Tool::Activity, "Refresh Activity"),
    ] {
        let harness = with_tool(tool);
        let head = harness
            .get_all_by_label(tool.pane().title())
            .find(|node| node.accesskit_node().toggled().is_none())
            .unwrap()
            .rect()
            .center()
            .y;
        let icon = harness.get_by_label(refresh).rect().center().y;
        assert!((icon - head).abs() < 8.0, "{refresh} sits in the title row");
    }
}
