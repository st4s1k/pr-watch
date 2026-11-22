// Every pane the window has.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Pane {
    Sidebar,
    List,
    Detail,
    Recent,
    Logs,
    Sessions,
    UiKit,
    Settings,
}

impl Pane {
    pub const ALL: [Pane; 8] = [
        Pane::Sidebar,
        Pane::List,
        Pane::Detail,
        Pane::Recent,
        Pane::Logs,
        Pane::Sessions,
        Pane::UiKit,
        Pane::Settings,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Pane::Sidebar => "Sidebar",
            Pane::List => "My PRs",
            Pane::Detail => "Detail",
            Pane::Recent => "Recent",
            Pane::Logs => "Logs",
            Pane::Sessions => "Sessions",
            Pane::UiKit => "UI kit",
            Pane::Settings => "Settings",
        }
    }
}
