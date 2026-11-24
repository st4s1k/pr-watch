use crate::menuaction::MenuAction;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuBarItem {
    pub action: MenuAction,
    pub title: String,
    pub enabled: bool,
}
