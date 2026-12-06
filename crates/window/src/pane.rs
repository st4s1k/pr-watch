use crate::mainview::MainView;
#[cfg(feature = "dev")]
use crate::standalone::Standalone;
use crate::tool::Tool;
use eframe::egui::Vec2;
#[cfg(feature = "dev")]
use prw_dev::panes::DevCard;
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
    #[cfg(feature = "dev")]
    BuildUsage,
    #[cfg(feature = "dev")]
    Runners,
    #[cfg(feature = "dev")]
    BuildSettings,
    #[cfg(feature = "dev")]
    Jobs,
    #[cfg(feature = "dev")]
    Sources,
    #[cfg(feature = "dev")]
    BuildNotifications,
    #[cfg(feature = "dev")]
    BuildErrors,
    #[cfg(feature = "dev")]
    BuildSessions,
    #[cfg(feature = "dev")]
    Released,
    #[cfg(feature = "dev")]
    Lanes,
    #[cfg(feature = "dev")]
    Topics,
    #[cfg(feature = "dev")]
    Digs,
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
        #[cfg(feature = "dev")]
        Pane::BuildUsage,
        #[cfg(feature = "dev")]
        Pane::Runners,
        #[cfg(feature = "dev")]
        Pane::BuildSettings,
        #[cfg(feature = "dev")]
        Pane::Jobs,
        #[cfg(feature = "dev")]
        Pane::Sources,
        #[cfg(feature = "dev")]
        Pane::BuildNotifications,
        #[cfg(feature = "dev")]
        Pane::BuildErrors,
        #[cfg(feature = "dev")]
        Pane::BuildSessions,
        #[cfg(feature = "dev")]
        Pane::Released,
        #[cfg(feature = "dev")]
        Pane::Lanes,
        #[cfg(feature = "dev")]
        Pane::Topics,
        #[cfg(feature = "dev")]
        Pane::Digs,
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
            Pane::UiKit
            | Pane::BuildUsage
            | Pane::Runners
            | Pane::BuildSettings
            | Pane::Jobs
            | Pane::Sources
            | Pane::BuildNotifications
            | Pane::BuildErrors
            | Pane::BuildSessions
            | Pane::Released
            | Pane::Lanes
            | Pane::Topics
            | Pane::Digs => None,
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
            #[cfg(feature = "dev")]
            Pane::BuildUsage => Some(Tool::BuildUsage),
            #[cfg(feature = "dev")]
            Pane::Runners => Some(Tool::Runners),
            #[cfg(feature = "dev")]
            Pane::BuildSettings => Some(Tool::BuildSettings),
            #[cfg(feature = "dev")]
            Pane::Jobs => Some(Tool::Jobs),
            #[cfg(feature = "dev")]
            Pane::Sources => Some(Tool::Sources),
            #[cfg(feature = "dev")]
            Pane::BuildNotifications => Some(Tool::BuildNotifications),
            #[cfg(feature = "dev")]
            Pane::BuildErrors => Some(Tool::BuildErrors),
            #[cfg(feature = "dev")]
            Pane::BuildSessions => Some(Tool::BuildSessions),
            #[cfg(feature = "dev")]
            Pane::Released => Some(Tool::Released),
            #[cfg(feature = "dev")]
            Pane::Lanes => Some(Tool::Lanes),
            #[cfg(feature = "dev")]
            Pane::Topics => Some(Tool::Topics),
            #[cfg(feature = "dev")]
            Pane::Digs => Some(Tool::Digs),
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
            Pane::UiKit
            | Pane::BuildUsage
            | Pane::Runners
            | Pane::BuildSettings
            | Pane::Jobs
            | Pane::Sources
            | Pane::BuildNotifications
            | Pane::BuildErrors
            | Pane::BuildSessions
            | Pane::Released
            | Pane::Lanes
            | Pane::Topics
            | Pane::Digs => None,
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
            | Pane::Draft
            | Pane::BuildUsage
            | Pane::Runners
            | Pane::BuildSettings
            | Pane::Jobs
            | Pane::Sources
            | Pane::BuildNotifications
            | Pane::BuildErrors
            | Pane::BuildSessions
            | Pane::Released
            | Pane::Lanes
            | Pane::Topics
            | Pane::Digs => None,
        }
    }

    #[cfg(feature = "dev")]
    pub fn dev_card(self) -> Option<DevCard> {
        match self {
            Pane::BuildUsage => Some(DevCard::BuildUsage),
            Pane::Runners => Some(DevCard::Runners),
            Pane::BuildSettings => Some(DevCard::BuildSettings),
            Pane::Jobs => Some(DevCard::Jobs),
            Pane::Sources => Some(DevCard::Sources),
            Pane::BuildNotifications => Some(DevCard::BuildNotifications),
            Pane::BuildErrors => Some(DevCard::BuildErrors),
            Pane::BuildSessions => Some(DevCard::BuildSessions),
            Pane::Released => Some(DevCard::Released),
            Pane::Lanes => Some(DevCard::Lanes),
            Pane::Topics => Some(DevCard::Topics),
            Pane::Digs => Some(DevCard::Digs),
            Pane::Sidebar
            | Pane::List
            | Pane::Reviews
            | Pane::Queue
            | Pane::Detail
            | Pane::Recent
            | Pane::Logs
            | Pane::Sessions
            | Pane::UiKit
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
            #[cfg(feature = "dev")]
            Pane::BuildUsage
            | Pane::Runners
            | Pane::BuildSettings
            | Pane::Jobs
            | Pane::Sources
            | Pane::BuildNotifications
            | Pane::BuildErrors
            | Pane::BuildSessions
            | Pane::Released
            | Pane::Lanes
            | Pane::Topics
            | Pane::Digs => false,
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
            #[cfg(feature = "dev")]
            Pane::BuildUsage => "Build usage",
            #[cfg(feature = "dev")]
            Pane::Runners => "Runners",
            #[cfg(feature = "dev")]
            Pane::BuildSettings => "Build settings",
            #[cfg(feature = "dev")]
            Pane::Jobs => "Jobs",
            #[cfg(feature = "dev")]
            Pane::Sources => "Sources",
            #[cfg(feature = "dev")]
            Pane::BuildNotifications => "Build notifications",
            #[cfg(feature = "dev")]
            Pane::BuildErrors => "Build errors",
            #[cfg(feature = "dev")]
            Pane::BuildSessions => "Build sessions",
            #[cfg(feature = "dev")]
            Pane::Released => "Released",
            #[cfg(feature = "dev")]
            Pane::Lanes => "Lanes",
            #[cfg(feature = "dev")]
            Pane::Topics => "Topics",
            #[cfg(feature = "dev")]
            Pane::Digs => "Digs",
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
