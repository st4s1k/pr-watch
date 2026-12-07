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
    Topics,
    #[cfg(feature = "dev")]
    Digs,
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
    pub const ALL: [Tool; 20] = [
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
        Tool::Runners,
        Tool::BuildSettings,
        Tool::Jobs,
        Tool::Sources,
        Tool::BuildNotifications,
        Tool::BuildErrors,
        Tool::BuildSessions,
        Tool::Released,
        Tool::Topics,
        Tool::Digs,
    ];

    #[cfg(not(feature = "dev"))]
    pub const DEFAULT_ORDER: [Tool; 9] = Self::ALL;

    #[cfg(feature = "dev")]
    pub const DEFAULT_ORDER: [Tool; 20] = [
        Tool::BuildUsage,
        Tool::Runners,
        Tool::BuildSettings,
        Tool::Jobs,
        Tool::Sources,
        Tool::BuildNotifications,
        Tool::BuildErrors,
        Tool::BuildSessions,
        Tool::Released,
        Tool::Topics,
        Tool::Digs,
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
            | Tool::Runners
            | Tool::BuildSettings
            | Tool::Jobs
            | Tool::Sources
            | Tool::BuildNotifications
            | Tool::BuildErrors
            | Tool::BuildSessions
            | Tool::Released
            | Tool::Topics
            | Tool::Digs => true,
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
            Tool::Runners => Pane::Runners,
            #[cfg(feature = "dev")]
            Tool::BuildSettings => Pane::BuildSettings,
            #[cfg(feature = "dev")]
            Tool::Jobs => Pane::Jobs,
            #[cfg(feature = "dev")]
            Tool::Sources => Pane::Sources,
            #[cfg(feature = "dev")]
            Tool::BuildNotifications => Pane::BuildNotifications,
            #[cfg(feature = "dev")]
            Tool::BuildErrors => Pane::BuildErrors,
            #[cfg(feature = "dev")]
            Tool::BuildSessions => Pane::BuildSessions,
            #[cfg(feature = "dev")]
            Tool::Released => Pane::Released,
            #[cfg(feature = "dev")]
            Tool::Topics => Pane::Topics,
            #[cfg(feature = "dev")]
            Tool::Digs => Pane::Digs,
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
            Tool::BuildUsage => Icon::Activity,
            #[cfg(feature = "dev")]
            Tool::Runners => Icon::Review,
            #[cfg(feature = "dev")]
            Tool::BuildSettings => Icon::Gear,
            #[cfg(feature = "dev")]
            Tool::Jobs => Icon::Queue,
            #[cfg(feature = "dev")]
            Tool::Sources => Icon::Commit,
            #[cfg(feature = "dev")]
            Tool::BuildNotifications => Icon::External,
            #[cfg(feature = "dev")]
            Tool::BuildErrors => Icon::Warning,
            #[cfg(feature = "dev")]
            Tool::BuildSessions => Icon::Sessions,
            #[cfg(feature = "dev")]
            Tool::Released => Icon::Check,
            #[cfg(feature = "dev")]
            Tool::Topics => Icon::Comment,
            #[cfg(feature = "dev")]
            Tool::Digs => Icon::Detail,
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
            | Tool::Runners
            | Tool::BuildSettings
            | Tool::Jobs
            | Tool::Sources
            | Tool::BuildNotifications
            | Tool::BuildErrors
            | Tool::BuildSessions
            | Tool::Released
            | Tool::Topics
            | Tool::Digs => Slot::RightTop,
        }
    }
}
