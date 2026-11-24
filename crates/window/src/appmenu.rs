use crate::framelayout::FrameLayout;
use crate::menuaction::MenuAction;
use crate::menubaritem::MenuBarItem;
use crate::pane::Pane;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppMenu {
    pub view_panes: Vec<MenuBarItem>,
}

impl AppMenu {
    pub fn build(frame: &FrameLayout, jira: bool, main_shown: bool) -> Self {
        let view_panes = Pane::ALL
            .iter()
            .copied()
            .filter(|pane| pane.in_view_menu(jira))
            .map(|pane| MenuBarItem {
                action: MenuAction::Show(pane),
                title: format!("Show {}", pane.title()),
                enabled: pane.standalone().is_some() || !main_shown || !frame.on_screen(pane),
            })
            .collect();
        Self { view_panes }
    }
}
