use crate::mainview::MainView;
use crate::pane::Pane;
use crate::panelsizes::PanelSizes;
use crate::slot::Slot;
use crate::slotstate::SlotState;
use crate::tool::Tool;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct FrameLayout {
    pub view: MainView,
    #[serde(default)]
    pub sizes: PanelSizes,
    pub left_top: SlotState,
    pub right_top: SlotState,
    pub left_bottom: SlotState,
    pub right_bottom: SlotState,
    #[serde(skip)]
    pub overlays: Vec<Pane>,
    #[serde(skip)]
    pub draft_open: bool,
}

impl Default for FrameLayout {
    fn default() -> Self {
        let mut frame = Self {
            view: MainView::MyPrs,
            sizes: PanelSizes::default(),
            left_top: SlotState::default(),
            right_top: SlotState::default(),
            left_bottom: SlotState::default(),
            right_bottom: SlotState::default(),
            overlays: Vec::new(),
            draft_open: false,
        };
        frame.normalize();
        frame.left_top.open = Some(Tool::Repos);
        frame.right_top.open = Some(Tool::Detail);
        frame
    }
}

impl FrameLayout {
    pub fn slot(&self, slot: Slot) -> &SlotState {
        match slot {
            Slot::LeftTop => &self.left_top,
            Slot::RightTop => &self.right_top,
            Slot::LeftBottom => &self.left_bottom,
            Slot::RightBottom => &self.right_bottom,
        }
    }

    pub fn slot_mut(&mut self, slot: Slot) -> &mut SlotState {
        match slot {
            Slot::LeftTop => &mut self.left_top,
            Slot::RightTop => &mut self.right_top,
            Slot::LeftBottom => &mut self.left_bottom,
            Slot::RightBottom => &mut self.right_bottom,
        }
    }

    pub fn slot_of(&self, tool: Tool) -> Option<Slot> {
        Slot::ALL
            .into_iter()
            .find(|&slot| self.slot(slot).tools.contains(&tool))
    }

    pub fn middle_pane(&self) -> Pane {
        if let Some(overlay) = self.overlays.last() {
            *overlay
        } else if self.draft_open {
            Pane::Draft
        } else {
            self.view.pane()
        }
    }

    pub fn set_view(&mut self, view: MainView) {
        if view != self.view {
            self.view = view;
            self.follow_view_panel(view);
        }
        self.overlays.clear();
        self.draft_open = false;
    }

    fn follow_view_panel(&mut self, view: MainView) {
        let own = view.panel();
        for slot in Slot::ALL {
            let state = self.slot_mut(slot);
            if state.open.is_some_and(Tool::is_view_panel) && state.tools.contains(&own) {
                state.open = Some(own);
            }
        }
    }

    fn slot_for(&mut self, tool: Tool) -> &mut SlotState {
        let slot = self.slot_of(tool).unwrap_or_else(|| {
            let default = tool.default_slot();
            self.slot_mut(default).tools.push(tool);
            default
        });
        self.slot_mut(slot)
    }

    pub fn toggle_tool(&mut self, tool: Tool) {
        let state = self.slot_for(tool);
        state.open = if state.open == Some(tool) {
            None
        } else {
            Some(tool)
        };
    }

    pub fn open_tool(&mut self, tool: Tool) {
        self.slot_for(tool).open = Some(tool);
    }

    pub fn focus_pane(&mut self, pane: Pane) {
        if let Some(view) = pane.main_view() {
            self.set_view(view);
        } else if let Some(tool) = pane.tool() {
            self.open_tool(tool);
        } else if pane == Pane::Draft {
            self.draft_open = true;
            self.overlays.clear();
        } else {
            self.overlays.retain(|held| *held != pane);
            self.overlays.push(pane);
        }
    }

    pub fn close_pane(&mut self, pane: Pane) {
        self.overlays.retain(|held| *held != pane);
        if pane == Pane::Draft {
            self.draft_open = false;
        }
        if pane == Pane::Tickets && self.view == MainView::MyTickets {
            self.view = MainView::MyPrs;
        }
        if let Some(tool) = pane.tool() {
            for slot in Slot::ALL {
                let state = self.slot_mut(slot);
                if state.open == Some(tool) {
                    state.open = None;
                }
            }
        }
    }

    pub fn on_screen(&self, pane: Pane) -> bool {
        if let Some(tool) = pane.tool() {
            Slot::ALL
                .into_iter()
                .any(|slot| self.slot(slot).open == Some(tool))
        } else {
            self.middle_pane() == pane
        }
    }

    pub fn holds(&self, pane: Pane) -> bool {
        self.overlays.contains(&pane) || self.on_screen(pane)
    }

    pub fn normalize(&mut self) {
        let mut seen = HashSet::new();
        for slot in Slot::ALL {
            let state = self.slot_mut(slot);
            state.tools.retain(|tool| seen.insert(*tool));
            if let Some(open) = state.open {
                if !state.tools.contains(&open) {
                    state.open = None;
                }
            }
        }
        for tool in Tool::ALL {
            if !seen.contains(&tool) {
                self.slot_mut(tool.default_slot()).tools.push(tool);
            }
        }
    }
}
