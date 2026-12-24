use crate::framelayout::{ChatTabSide, DraftState, FrameLayout};
use crate::mainview::MainView;
use crate::panelsizes::PanelSizes;
use crate::slotstate::SlotState;
use crate::tool::Tool;
use prw_ui::theme;
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(untagged)]
enum MaybeChatTabSide {
    Known(ChatTabSide),
    Unknown(serde::de::IgnoredAny),
}

impl Default for MaybeChatTabSide {
    fn default() -> Self {
        Self::Known(ChatTabSide::Top)
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum MaybeView {
    Known(MainView),
    Unknown(serde::de::IgnoredAny),
}

#[derive(Deserialize)]
#[serde(untagged)]
enum MaybeTool {
    Known(Tool),
    Unknown(serde::de::IgnoredAny),
}

#[derive(Deserialize)]
struct KeptSlot {
    #[serde(default)]
    tools: Vec<MaybeTool>,
    #[serde(default)]
    open: Option<MaybeTool>,
}

impl KeptSlot {
    fn into_slot(self) -> SlotState {
        let tools: Vec<Tool> = self
            .tools
            .into_iter()
            .filter_map(|t| match t {
                MaybeTool::Known(tool) => Some(tool),
                MaybeTool::Unknown(_) => None,
            })
            .collect();
        let open = match self.open {
            Some(MaybeTool::Known(tool)) if tools.contains(&tool) => Some(tool),
            _ => None,
        };
        SlotState { tools, open }
    }
}

#[derive(Deserialize)]
pub struct KeptFrame {
    #[serde(default)]
    version: u32,
    view: MaybeView,
    #[serde(default)]
    sizes: PanelSizes,
    #[serde(default)]
    chat_tabs: MaybeChatTabSide,
    #[serde(default = "KeptFrame::default_chat_tab_width")]
    chat_tab_width: f32,
    #[serde(default = "KeptFrame::default_true")]
    left_labels: bool,
    #[serde(default = "KeptFrame::default_true")]
    right_labels: bool,
    #[cfg(feature = "dev")]
    #[serde(default = "KeptFrame::default_true")]
    dev_tools: bool,
    left_top: KeptSlot,
    right_top: KeptSlot,
    left_bottom: KeptSlot,
    right_bottom: KeptSlot,
}

impl KeptFrame {
    fn default_true() -> bool {
        true
    }

    fn default_chat_tab_width() -> f32 {
        theme::TAB_RAIL_WIDTH
    }

    pub fn into_frame(self) -> FrameLayout {
        let view = match self.view {
            MaybeView::Known(view) => view,
            MaybeView::Unknown(_) => MainView::MyPrs,
        };
        let left_top = self.left_top.into_slot();
        let right_top = self.right_top.into_slot();
        let last_opened_side = if right_top.open.is_some() {
            Some(crate::slot::Slot::RightTop)
        } else if left_top.open.is_some() {
            Some(crate::slot::Slot::LeftTop)
        } else {
            None
        };
        let chat_tabs = match self.chat_tabs {
            MaybeChatTabSide::Known(side) => side,
            MaybeChatTabSide::Unknown(_) => ChatTabSide::Top,
        };
        FrameLayout {
            version: self.version,
            view,
            chat_tabs,
            chat_tab_width: ChatTabSide::clamp_width(self.chat_tab_width),
            left_labels: self.left_labels,
            right_labels: self.right_labels,
            #[cfg(feature = "dev")]
            dev_tools: self.dev_tools,
            left_top,
            right_top,
            left_bottom: self.left_bottom.into_slot(),
            right_bottom: self.right_bottom.into_slot(),
            #[cfg(feature = "dev")]
            windows: Vec::new(),
            modal: None,
            draft: DraftState::Closed,
            last_opened_side,
            side_fit: crate::framelayout::SideFit::Both,
            sizes: self.sizes,
        }
    }
}
