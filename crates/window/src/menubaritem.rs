use crate::menuaction::MenuAction;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuBarItem {
    pub action: MenuAction,
    pub name: &'static str,
    pub enabled: bool,
}

impl MenuBarItem {
    pub fn title(&self) -> String {
        format!("Show {}", self.name)
    }
}
