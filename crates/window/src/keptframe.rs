use crate::framelayout::FrameLayout;
use crate::mainview::MainView;
use crate::panelsizes::PanelSizes;
use crate::slotstate::SlotState;
use crate::tool::Tool;
use serde::Deserialize;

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
    view: MainView,
    #[serde(default)]
    sizes: PanelSizes,
    left_top: KeptSlot,
    right_top: KeptSlot,
    left_bottom: KeptSlot,
    right_bottom: KeptSlot,
}

impl KeptFrame {
    pub fn into_frame(self) -> FrameLayout {
        FrameLayout {
            view: self.view,
            left_top: self.left_top.into_slot(),
            right_top: self.right_top.into_slot(),
            left_bottom: self.left_bottom.into_slot(),
            right_bottom: self.right_bottom.into_slot(),
            #[cfg(feature = "dev")]
            windows: Vec::new(),
            modal: None,
            draft_open: false,
            sizes: self.sizes,
        }
    }
}
