use crate::common;

use common::watching::{window, Watching};
use egui_kittest::{
    kittest::{NodeT, Queryable},
    Harness,
};
use prw_ui::theme;
use prw_window::app::App;
use prw_window::chatstate::ChatUse;
use prw_window::pane::Pane;
use prw_window::tool::Tool;

fn with_tool(tool: Tool) -> Harness<'static, App> {
    let (prw, _) = Watching::new();
    let mut harness = window("panelclose.json", prw);
    if !harness.state().on_screen(tool.pane()) {
        harness.state_mut().toggle_tool(tool);
    }
    harness.run_steps(8);
    assert!(harness.state().on_screen(tool.pane()), "{tool:?} is shown");
    harness
}

fn stripe_is_on(harness: &Harness<'static, App>, tool: Tool) -> bool {
    let title = tool.pane().title();
    let prefix = format!("{title}: ");
    harness
        .query_all_by_label_contains(title)
        .find_map(|node| {
            let label = node.accesskit_node().label()?;
            (label == title || label.starts_with(&prefix))
                .then(|| node.accesskit_node().toggled())
                .flatten()
        })
        .is_some_and(|t| t == eframe::egui::accesskit::Toggled::True)
}

#[test]
fn every_open_panel_has_a_close_mark_that_closes_it_and_keeps_head_row_height() {
    for tool in Tool::ALL {
        let mut harness = with_tool(tool);
        let title = tool.pane().title();
        let close_label = format!("Close {title}");
        let close_rect = harness.get_by_label(&close_label).rect();
        let pane_rect = harness.state().pane_rect(tool.pane()).unwrap();
        assert!(
            (close_rect.height() - theme::HEAD_ROW).abs() <= 0.5,
            "{tool:?} close button height {} != {}",
            close_rect.height(),
            theme::HEAD_ROW
        );
        assert!(
            close_rect.top() >= pane_rect.top() - 1.0
                && close_rect.bottom() <= pane_rect.top() + theme::HEAD_ROW + 1.0,
            "{tool:?} close button {close_rect:?} not inside head row of {pane_rect:?}"
        );
        assert!(stripe_is_on(&harness, tool), "{tool:?} stripe button is on");

        harness.get_by_label(&close_label).click();
        harness.run_steps(4);

        let slot = harness.state().frame.slot_of(tool).unwrap();
        assert_eq!(
            harness.state().frame.open_in(slot),
            None,
            "{tool:?} slot is empty after close"
        );
        assert!(
            !harness.state().on_screen(tool.pane()),
            "{tool:?} is off screen after close"
        );
        assert!(
            !stripe_is_on(&harness, tool),
            "{tool:?} stripe button is off after close"
        );
    }
}

#[test]
fn chat_with_one_tab_has_one_close_button_in_head_row() {
    let mut harness = with_tool(Tool::Chat);
    harness.state_mut().open_chat(ChatUse::ticket("SHOP-4664"));
    harness.run_steps(10);
    let title = ChatUse::ticket("SHOP-4664").title;
    let close_label = format!("Close {title}");
    assert_eq!(
        harness.query_all_by_label(&close_label).count(),
        1,
        "one Close button for chat"
    );
    assert_eq!(
        harness.query_all_by_label(&format!("Hide {title}")).count(),
        0,
        "no Hide button for single-tab chat"
    );
    let close_rect = harness.get_by_label(&close_label).rect();
    let pane_rect = harness.state().pane_rect(Pane::Chat).unwrap();
    assert!(
        (close_rect.height() - theme::HEAD_ROW).abs() <= 0.5,
        "chat close height {}",
        close_rect.height()
    );
    assert!(
        close_rect.top() >= pane_rect.top() - 1.0
            && close_rect.bottom() <= pane_rect.top() + theme::HEAD_ROW + 1.0,
        "chat close {close_rect:?} inside head row of {pane_rect:?}"
    );
    harness.get_by_label(&close_label).click();
    harness.run_steps(4);
    assert!(!harness.state().on_screen(Pane::Chat));
}
