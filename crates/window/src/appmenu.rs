use crate::framelayout::FrameLayout;
use crate::menuaction::MenuAction;
use crate::menubaritem::MenuBarItem;
use crate::pane::Pane;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppMenu {
    pub view_panes: Vec<MenuBarItem>,
    #[cfg(feature = "dev")]
    pub dev_panes: Vec<MenuBarItem>,
}

impl AppMenu {
    pub fn build(frame: &FrameLayout, jira: bool, main_shown: bool) -> Self {
        let view_panes = Pane::ALL
            .iter()
            .copied()
            .filter(|pane| pane.in_view_menu(jira))
            .map(|pane| MenuBarItem {
                action: MenuAction::Show(pane),
                name: pane.title(),
                enabled: Self::pane_enabled(frame, pane, main_shown),
            })
            .collect();
        #[cfg(feature = "dev")]
        let dev_panes: Vec<MenuBarItem> = if frame.dev_tools_on() {
            let mut items: Vec<MenuBarItem> = Pane::ALL
                .iter()
                .copied()
                .filter(|pane| pane.dev_card().is_some())
                .map(|pane| MenuBarItem {
                    action: MenuAction::Show(pane),
                    name: pane.title(),
                    enabled: Self::pane_enabled(frame, pane, main_shown),
                })
                .collect();
            items.push(MenuBarItem {
                action: MenuAction::DevChat,
                name: "Dev chat",
                enabled: true,
            });
            items
        } else {
            Vec::new()
        };
        Self {
            view_panes,
            #[cfg(feature = "dev")]
            dev_panes,
        }
    }

    fn pane_enabled(frame: &FrameLayout, pane: Pane, main_shown: bool) -> bool {
        #[cfg(feature = "dev")]
        if pane.standalone().is_some() {
            return true;
        }
        pane.modal_size().is_some() || !main_shown || !frame.on_screen(pane)
    }
}
