use crate::mainview::MainView;
#[cfg(feature = "dev")]
use crate::standalone::Standalone;
use crate::tool::Tool;
use eframe::egui::Vec2;
use prw_ui::theme;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, Serialize, Deserialize)]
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

    pub fn main_view(self) -> Option<MainView> {
        match self {
            Pane::Reviews => Some(MainView::Reviews),
            Pane::List => Some(MainView::MyPrs),
            Pane::Tickets => Some(MainView::MyTickets),
            Pane::Sidebar
            | Pane::Queue
            | Pane::Detail
            | Pane::Recent
            | Pane::Logs
            | Pane::Sessions
            | Pane::Settings
            | Pane::Welcome
            | Pane::Errors
            | Pane::Activity
            | Pane::Usage
            | Pane::Chat
            | Pane::Draft => None,
            #[cfg(feature = "dev")]
            Pane::UiKit => None,
        }
    }

    pub fn tool(self) -> Option<Tool> {
        match self {
            Pane::Sidebar => Some(Tool::Repos),
            Pane::Detail => Some(Tool::Detail),
            Pane::Queue => Some(Tool::ReviewQueue),
            Pane::Chat => Some(Tool::Chat),
            Pane::Sessions => Some(Tool::Sessions),
            Pane::Logs => Some(Tool::Logs),
            Pane::Activity => Some(Tool::Activity),
            Pane::Errors => Some(Tool::Errors),
            Pane::Recent => Some(Tool::Recent),
            Pane::List
            | Pane::Reviews
            | Pane::Tickets
            | Pane::Settings
            | Pane::Welcome
            | Pane::Usage
            | Pane::Draft => None,
            #[cfg(feature = "dev")]
            Pane::UiKit => None,
        }
    }

    pub fn modal_size(self) -> Option<Vec2> {
        match self {
            Pane::Settings => Some(theme::SETTINGS_MODAL),
            Pane::Welcome => Some(theme::WELCOME_MODAL),
            Pane::Usage => Some(theme::USAGE_MODAL),
            Pane::Sidebar
            | Pane::List
            | Pane::Reviews
            | Pane::Queue
            | Pane::Detail
            | Pane::Recent
            | Pane::Logs
            | Pane::Sessions
            | Pane::Tickets
            | Pane::Errors
            | Pane::Activity
            | Pane::Chat
            | Pane::Draft => None,
            #[cfg(feature = "dev")]
            Pane::UiKit => None,
        }
    }

    #[cfg(feature = "dev")]
    pub fn standalone(self) -> Option<Standalone> {
        match self {
            Pane::UiKit => Some(Standalone::UiKit),
            Pane::Sidebar
            | Pane::List
            | Pane::Reviews
            | Pane::Queue
            | Pane::Detail
            | Pane::Recent
            | Pane::Logs
            | Pane::Sessions
            | Pane::Settings
            | Pane::Welcome
            | Pane::Tickets
            | Pane::Errors
            | Pane::Activity
            | Pane::Usage
            | Pane::Chat
            | Pane::Draft => None,
        }
    }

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
            Pane::Sidebar => "Repos",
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
