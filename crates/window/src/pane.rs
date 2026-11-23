// Every pane the window has.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Pane {
    Sidebar,
    List,
    Reviews,
    Queue,
    Detail,
    Recent,
    Logs,
    Sessions,
    #[cfg(feature = "dev")]
    UiKit,
    Settings,
    Welcome,
    Tickets,
    Errors,
    Activity,
    Usage,
    Chat,
    Draft,
}

impl Pane {
    pub const ALL: &'static [Pane] = &[
        Pane::Sidebar,
        Pane::List,
        Pane::Reviews,
        Pane::Queue,
        Pane::Tickets,
        Pane::Detail,
        Pane::Recent,
        Pane::Logs,
        Pane::Sessions,
        Pane::Errors,
        Pane::Activity,
        Pane::Usage,
        Pane::Chat,
        Pane::Draft,
        #[cfg(feature = "dev")]
        Pane::UiKit,
        Pane::Settings,
        Pane::Welcome,
    ];

    /// Whether the pane opens as a tab of the main group, where it has room, and not as a strip of its own.
    pub fn opens_in_the_main_tabs(self) -> bool {
        #[cfg(feature = "dev")]
        if self == Pane::UiKit {
            return true;
        }
        matches!(
            self,
            Pane::Settings
                | Pane::Welcome
                | Pane::Tickets
                | Pane::Reviews
                | Pane::Queue
                | Pane::Errors
                | Pane::Activity
                | Pane::Usage
                | Pane::Draft
        )
    }

    /// How much room a pane that opens as a strip of its own takes next to the others: a chat needs twice a list's width.
    pub fn strip_share(self) -> f32 {
        if self == Pane::Chat {
            2.0
        } else {
            1.0
        }
    }

    /// Whether the View menu lists the pane: Welcome has its place in Help, the Draft opens from the chat that drafts it, and My
    /// tickets exists only while Jira is signed in (`jira`).
    pub fn in_view_menu(self, jira: bool) -> bool {
        match self {
            Pane::Welcome | Pane::Draft => false,
            Pane::Tickets => jira,
            Pane::Sidebar
            | Pane::List
            | Pane::Reviews
            | Pane::Queue
            | Pane::Detail
            | Pane::Recent
            | Pane::Logs
            | Pane::Sessions
            | Pane::Errors
            | Pane::Activity
            | Pane::Usage
            | Pane::Chat
            | Pane::Settings => true,
            #[cfg(feature = "dev")]
            Pane::UiKit => true,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Pane::Sidebar => "Sidebar",
            Pane::List => "My PRs",
            Pane::Reviews => "PR reviews",
            Pane::Queue => "Review queue",
            Pane::Detail => "Detail",
            Pane::Recent => "Recent",
            Pane::Logs => "Logs",
            Pane::Sessions => "Sessions",
            #[cfg(feature = "dev")]
            Pane::UiKit => "UI kit",
            Pane::Settings => "Settings",
            Pane::Welcome => "Welcome",
            Pane::Tickets => "My tickets",
            Pane::Errors => "Errors",
            Pane::Activity => "Activity",
            Pane::Usage => "Usage",
            Pane::Chat => "Chat",
            Pane::Draft => "Draft",
        }
    }
}
