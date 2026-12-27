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
    Usage,
    Sessions,
    Logs,
    Activity,
    Errors,
    Recent,
    Terminal,
}

impl Tool {
    pub const ALL: [Tool; 11] = [
        Tool::Repos,
        Tool::Detail,
        Tool::ReviewQueue,
        Tool::Chat,
        Tool::Usage,
        Tool::Sessions,
        Tool::Logs,
        Tool::Activity,
        Tool::Errors,
        Tool::Recent,
        Tool::Terminal,
    ];

    pub const DEFAULT_ORDER: [Tool; 11] = Self::ALL;

    pub fn is_dev(self) -> bool {
        false
    }

    pub fn pane(self) -> Pane {
        match self {
            Tool::Repos => Pane::Sidebar,
            Tool::Detail => Pane::Detail,
            Tool::ReviewQueue => Pane::Queue,
            Tool::Chat => Pane::Chat,
            Tool::Usage => Pane::Usage,
            Tool::Sessions => Pane::Sessions,
            Tool::Logs => Pane::Logs,
            Tool::Activity => Pane::Activity,
            Tool::Errors => Pane::Errors,
            Tool::Recent => Pane::Recent,
            Tool::Terminal => Pane::Terminal,
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Tool::Repos => Icon::Repos,
            Tool::Detail => Icon::Detail,
            Tool::ReviewQueue => Icon::Queue,
            Tool::Chat => Icon::Comment,
            Tool::Usage => Icon::Gauge,
            Tool::Sessions => Icon::Sessions,
            Tool::Logs => Icon::Logs,
            Tool::Activity => Icon::Activity,
            Tool::Errors => Icon::Warning,
            Tool::Recent => Icon::BottomPanel,
            Tool::Terminal => Icon::Terminal,
        }
    }

    pub fn is_view_panel(self) -> bool {
        matches!(self, Tool::Detail | Tool::ReviewQueue)
    }

    pub fn default_slot(self) -> Slot {
        if matches!(
            self,
            Tool::Sessions
                | Tool::Logs
                | Tool::Activity
                | Tool::Errors
                | Tool::Recent
                | Tool::Terminal
        ) {
            Slot::LeftBottom
        } else {
            Slot::RightTop
        }
    }
}
