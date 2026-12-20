use crate::framelayout::{DraftState, FrameLayout};
use crate::mainview::MainView;
use crate::panelsizes::PanelSizes;
use crate::slotstate::SlotState;
use crate::tool::Tool;
use serde::Deserialize;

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
        FrameLayout {
            version: self.version,
            view,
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
