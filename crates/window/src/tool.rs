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
}

impl Tool {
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
        }
    }

    pub fn is_view_panel(self) -> bool {
        matches!(self, Tool::Detail | Tool::ReviewQueue)
    }

    pub fn default_slot(self) -> Slot {
        match self {
            Tool::Repos => Slot::LeftTop,
            Tool::Detail | Tool::ReviewQueue | Tool::Chat => Slot::RightTop,
            Tool::Sessions | Tool::Logs | Tool::Activity | Tool::Errors | Tool::Recent => {
                Slot::LeftBottom
            }
        }
    }
}
