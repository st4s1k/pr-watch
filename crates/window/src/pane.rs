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
    Welcome,
}

impl Pane {
    pub const ALL: [Pane; 9] = [
        Pane::Sidebar,
        Pane::List,
        Pane::Detail,
        Pane::Recent,
        Pane::Logs,
        Pane::Sessions,
        Pane::UiKit,
        Pane::Settings,
        Pane::Welcome,
    ];

    /// Whether the pane opens as a tab of the main group, where it has room, and not as a strip of its own.
    pub fn opens_in_the_main_tabs(self) -> bool {
        matches!(self, Pane::UiKit | Pane::Settings | Pane::Welcome)
    }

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
            Pane::Welcome => "Welcome",
        }
    }
}
