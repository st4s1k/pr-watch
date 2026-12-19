use crate::pane::Pane;
use crate::slot::Slot;
use prw_ui::icons::Icon;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, Serialize, Deserialize)]
pub enum Tool {
    Repos,
    Detail,
    ReviewQueue,
    Chat,
    Sessions,
    Logs,
    Activity,
    Errors,
    Recent,
    Terminal,
    #[cfg(feature = "dev")]
    BuildUsage,
    #[cfg(feature = "dev")]
    #[serde(
        alias = "Runners",
        alias = "Jobs",
        alias = "BuildSessions",
        alias = "Released"
    )]
    BuildActivity,
    #[cfg(feature = "dev")]
    #[serde(alias = "BuildErrors", alias = "BuildNotifications")]
    BuildAlerts,
    #[cfg(feature = "dev")]
    #[serde(alias = "Digs")]
    Topics,
    #[cfg(feature = "dev")]
    #[serde(alias = "Sources")]
    BuildSettings,
}

impl Tool {
    #[cfg(not(feature = "dev"))]
    pub const ALL: [Tool; 10] = [
        Tool::Repos,
        Tool::Detail,
        Tool::ReviewQueue,
        Tool::Chat,
        Tool::Sessions,
        Tool::Logs,
        Tool::Activity,
        Tool::Errors,
        Tool::Recent,
        Tool::Terminal,
    ];

    #[cfg(feature = "dev")]
    pub const ALL: [Tool; 15] = [
        Tool::Repos,
        Tool::Detail,
        Tool::ReviewQueue,
        Tool::Chat,
        Tool::Sessions,
        Tool::Logs,
        Tool::Activity,
        Tool::Errors,
        Tool::Recent,
        Tool::Terminal,
        Tool::BuildUsage,
        Tool::BuildActivity,
        Tool::BuildAlerts,
        Tool::Topics,
        Tool::BuildSettings,
    ];

    #[cfg(not(feature = "dev"))]
    pub const DEFAULT_ORDER: [Tool; 10] = Self::ALL;

    #[cfg(feature = "dev")]
    pub const DEFAULT_ORDER: [Tool; 15] = Self::ALL;

    pub fn is_dev(self) -> bool {
        match self {
            Tool::Repos
            | Tool::Detail
            | Tool::ReviewQueue
            | Tool::Chat
            | Tool::Sessions
            | Tool::Logs
            | Tool::Activity
            | Tool::Errors
            | Tool::Recent
            | Tool::Terminal => false,
            #[cfg(feature = "dev")]
            Tool::BuildUsage
            | Tool::BuildActivity
            | Tool::BuildAlerts
            | Tool::Topics
            | Tool::BuildSettings => true,
        }
    }

    pub fn pane(self) -> Pane {
        match self {
            Tool::Repos => Pane::Sidebar,
            Tool::Detail => Pane::Detail,
            Tool::ReviewQueue => Pane::Queue,
            Tool::Chat => Pane::Chat,
            Tool::Sessions => Pane::Sessions,
            Tool::Logs => Pane::Logs,
            Tool::Activity => Pane::Activity,
            Tool::Errors => Pane::Errors,
            Tool::Recent => Pane::Recent,
            Tool::Terminal => Pane::Terminal,
            #[cfg(feature = "dev")]
            Tool::BuildUsage => Pane::BuildUsage,
            #[cfg(feature = "dev")]
            Tool::BuildActivity => Pane::BuildActivity,
            #[cfg(feature = "dev")]
            Tool::BuildAlerts => Pane::BuildAlerts,
            #[cfg(feature = "dev")]
            Tool::Topics => Pane::Topics,
            #[cfg(feature = "dev")]
            Tool::BuildSettings => Pane::BuildSettings,
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Tool::Repos => Icon::Repos,
            Tool::Detail => Icon::Detail,
            Tool::ReviewQueue => Icon::Queue,
            Tool::Chat => Icon::Comment,
            Tool::Sessions => Icon::Sessions,
            Tool::Logs => Icon::Logs,
            Tool::Activity => Icon::Activity,
            Tool::Errors => Icon::Warning,
            Tool::Recent => Icon::BottomPanel,
            Tool::Terminal => Icon::Terminal,
            #[cfg(feature = "dev")]
            Tool::BuildUsage => Icon::Gauge,
            #[cfg(feature = "dev")]
            Tool::BuildActivity => Icon::Activity,
            #[cfg(feature = "dev")]
            Tool::BuildAlerts => Icon::Bell,
            #[cfg(feature = "dev")]
            Tool::Topics => Icon::Notebook,
            #[cfg(feature = "dev")]
            Tool::BuildSettings => Icon::Gear,
        }
    }

    pub fn is_view_panel(self) -> bool {
        matches!(self, Tool::Detail | Tool::ReviewQueue)
    }

    pub fn default_slot(self) -> Slot {
        match self {
            Tool::Repos | Tool::Detail | Tool::ReviewQueue | Tool::Chat => Slot::RightTop,
            Tool::Sessions
            | Tool::Logs
            | Tool::Activity
            | Tool::Errors
            | Tool::Recent
            | Tool::Terminal => Slot::LeftBottom,
            #[cfg(feature = "dev")]
            Tool::BuildUsage
            | Tool::BuildActivity
            | Tool::BuildAlerts
            | Tool::Topics
            | Tool::BuildSettings => Slot::RightTop,
        }
    }
}
