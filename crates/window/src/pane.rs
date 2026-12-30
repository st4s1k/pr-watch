use crate::mainview::MainView;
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
    Terminal,
    Logs,
    Sessions,
    Settings,
    Welcome,
    Tickets,
    Mentions,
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
        Pane::Mentions,
        Pane::Detail,
        Pane::Recent,
        Pane::Terminal,
        Pane::Logs,
        Pane::Sessions,
        Pane::Errors,
        Pane::Activity,
        Pane::Usage,
        Pane::Chat,
        Pane::Draft,
        Pane::Settings,
        Pane::Welcome,
    ];

    pub fn main_view(self) -> Option<MainView> {
        match self {
            Pane::Reviews => Some(MainView::Reviews),
            Pane::List => Some(MainView::MyPrs),
            Pane::Tickets => Some(MainView::MyTickets),
            Pane::Mentions => Some(MainView::Mentions),
            Pane::Sidebar
            | Pane::Queue
            | Pane::Detail
            | Pane::Recent
            | Pane::Terminal
            | Pane::Logs
            | Pane::Sessions
            | Pane::Settings
            | Pane::Welcome
            | Pane::Errors
            | Pane::Activity
            | Pane::Usage
            | Pane::Chat
            | Pane::Draft => None,
        }
    }

    pub fn tool(self) -> Option<Tool> {
        match self {
            Pane::Sidebar => Some(Tool::Repos),
            Pane::Detail => Some(Tool::Detail),
            Pane::Queue => Some(Tool::ReviewQueue),
            Pane::Chat => Some(Tool::Chat),
            Pane::Usage => Some(Tool::Usage),
            Pane::Sessions => Some(Tool::Sessions),
            Pane::Logs => Some(Tool::Logs),
            Pane::Activity => Some(Tool::Activity),
            Pane::Errors => Some(Tool::Errors),
            Pane::Recent => Some(Tool::Recent),
            Pane::Terminal => Some(Tool::Terminal),
            Pane::List
            | Pane::Reviews
            | Pane::Tickets
            | Pane::Mentions
            | Pane::Settings
            | Pane::Welcome
            | Pane::Draft => None,
        }
    }

    pub fn modal_grows(self) -> bool {
        matches!(self, Pane::Welcome)
    }

    pub fn modal_size(self) -> Option<Vec2> {
        if self == Pane::Settings {
            Some(theme::SETTINGS_MODAL)
        } else if self == Pane::Welcome {
            Some(theme::WELCOME_MODAL)
        } else {
            None
        }
    }

    pub fn in_view_menu(self, jira: bool) -> bool {
        match self {
            Pane::Welcome | Pane::Draft | Pane::Mentions => false,
            Pane::List => cfg!(feature = "plus"),
            Pane::Tickets => cfg!(feature = "plus") && jira,
            Pane::Sidebar
            | Pane::Reviews
            | Pane::Queue
            | Pane::Detail
            | Pane::Recent
            | Pane::Terminal
            | Pane::Logs
            | Pane::Sessions
            | Pane::Errors
            | Pane::Activity
            | Pane::Usage
            | Pane::Chat
            | Pane::Settings => true,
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
            Pane::Terminal => "Terminal",
            Pane::Logs => "Logs",
            Pane::Sessions => "Sessions",
            Pane::Settings => "Settings",
            Pane::Welcome => "Welcome",
            Pane::Tickets => "My tickets",
            Pane::Mentions => "Mentions",
            Pane::Errors => "Errors",
            Pane::Activity => "Activity",
            Pane::Usage => "Usage",
            Pane::Chat => "Chat",
            Pane::Draft => "Draft",
        }
    }
}
