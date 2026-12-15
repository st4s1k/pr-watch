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
    pub const ALL: [Tool; 9] = [
        Tool::Repos,
        Tool::Detail,
        Tool::ReviewQueue,
        Tool::Chat,
        Tool::Sessions,
        Tool::Logs,
        Tool::Activity,
        Tool::Errors,
        Tool::Recent,
    ];

    #[cfg(feature = "dev")]
    pub const ALL: [Tool; 14] = [
        Tool::Repos,
        Tool::Detail,
        Tool::ReviewQueue,
        Tool::Chat,
        Tool::Sessions,
        Tool::Logs,
        Tool::Activity,
        Tool::Errors,
        Tool::Recent,
        Tool::BuildUsage,
        Tool::BuildActivity,
        Tool::BuildAlerts,
        Tool::Topics,
        Tool::BuildSettings,
    ];

    #[cfg(not(feature = "dev"))]
    pub const DEFAULT_ORDER: [Tool; 9] = Self::ALL;

    #[cfg(feature = "dev")]
    pub const DEFAULT_ORDER: [Tool; 14] = Self::ALL;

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
            | Tool::Recent => false,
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
            Tool::Sessions | Tool::Logs | Tool::Activity | Tool::Errors | Tool::Recent => {
                Slot::LeftBottom
            }
            #[cfg(feature = "dev")]
            Tool::BuildUsage
            | Tool::BuildActivity
            | Tool::BuildAlerts
            | Tool::Topics
            | Tool::BuildSettings => Slot::RightTop,
        }
    }
}
