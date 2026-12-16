use crate::mainview::MainView;
use crate::pane::Pane;
use crate::panelsizes::PanelSizes;
use crate::slot::Slot;
use crate::slotstate::SlotState;
#[cfg(feature = "dev")]
use crate::standalone::Standalone;
use crate::tool::Tool;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum DraftState {
    #[default]
    Closed,
    Open,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct FrameLayout {
    #[serde(default)]
    pub version: u32,
    pub view: MainView,
    #[serde(default)]
    pub sizes: PanelSizes,
    #[serde(default = "FrameLayout::default_true")]
    pub left_labels: bool,
    #[serde(default = "FrameLayout::default_true")]
    pub right_labels: bool,
    #[cfg(feature = "dev")]
    #[serde(default = "FrameLayout::default_true")]
    pub dev_tools: bool,
    pub left_top: SlotState,
    pub right_top: SlotState,
    pub left_bottom: SlotState,
    pub right_bottom: SlotState,
    #[cfg(feature = "dev")]
    #[serde(skip)]
    pub windows: Vec<Standalone>,
    #[serde(skip)]
    pub modal: Option<Pane>,
    #[serde(skip)]
    pub draft: DraftState,
    #[serde(skip)]
    pub last_opened_side: Option<Slot>,
}

impl Default for FrameLayout {
    fn default() -> Self {
        let mut frame = Self {
            version: Self::VERSION,
            view: if cfg!(feature = "plus") {
                MainView::MyPrs
            } else {
                MainView::Reviews
            },
            sizes: PanelSizes::default(),
            left_labels: true,
            right_labels: false,
            #[cfg(feature = "dev")]
            dev_tools: true,
            left_top: SlotState::default(),
            right_top: SlotState::default(),
            left_bottom: SlotState::default(),
            right_bottom: SlotState::default(),
            #[cfg(feature = "dev")]
            windows: Vec::new(),
            modal: None,
            draft: DraftState::Closed,
            last_opened_side: Some(Slot::RightTop),
        };
        frame.normalize();
        frame
    }
}

impl FrameLayout {
    pub const VERSION: u32 = 4;

    fn default_true() -> bool {
        true
    }

    pub fn dev_tools_on(&self) -> bool {
        #[cfg(feature = "dev")]
        {
            self.dev_tools
        }
        #[cfg(not(feature = "dev"))]
        {
            false
        }
    }

    #[cfg(feature = "dev")]
    pub fn set_dev_tools(&mut self, on: bool) {
        self.dev_tools = on;
        if !on && self.view.is_dev() {
            self.view = MainView::MyPrs;
        }
    }

    pub fn open_in(&self, slot: Slot) -> Option<Tool> {
        self.slot(slot)
            .open
            .filter(|tool| self.dev_tools_on() || !tool.is_dev())
    }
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
        if self.draft == DraftState::Open {
            Pane::Draft
        } else {
            self.view.pane()
        }
    }

    pub fn set_view(&mut self, view: MainView) {
        #[cfg(not(feature = "plus"))]
        if view != MainView::Reviews {
            return;
        }
        if !self.dev_tools_on() && view.is_dev() {
            return;
        }
        if view != self.view {
            self.view = view;
            self.follow_view_panel(view);
        }
        self.draft = DraftState::Closed;
    }

    fn follow_view_panel(&mut self, view: MainView) {
        let Some(own) = view.panel() else {
            return;
        };
        let Some(from) = Slot::ALL.into_iter().find(|&slot| {
            self.slot(slot)
                .open
                .is_some_and(|tool| tool.is_view_panel() && tool != own)
        }) else {
            return;
        };
        let home = self.slot_for(own);
        if home.open.is_some_and(|tool| !tool.is_view_panel()) {
            return;
        }
        home.open = Some(own);
        let home = self.slot_of(own);
        if let Some(slot) = home {
            self.record_side(slot);
        }
        if Some(from) != home {
            self.slot_mut(from).open = None;
        }
    }

    fn record_side(&mut self, slot: Slot) {
        if matches!(slot, Slot::LeftTop | Slot::RightTop) {
            self.last_opened_side = Some(slot);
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
        if !self.dev_tools_on() && tool.is_dev() {
            return;
        }
        let opened = {
            let state = self.slot_for(tool);
            if state.open == Some(tool) {
                state.open = None;
                false
            } else {
                state.open = Some(tool);
                true
            }
        };
        if opened {
            if let Some(slot) = self.slot_of(tool) {
                self.record_side(slot);
            }
        }
    }

    pub fn move_tool(&mut self, tool: Tool, to: Slot, at: usize) {
        let dev_tools = self.dev_tools_on();
        let was_open = Slot::ALL
            .into_iter()
            .any(|slot| self.slot(slot).open == Some(tool));
        for slot in Slot::ALL {
            let state = self.slot_mut(slot);
            state.tools.retain(|other| *other != tool);
            if state.open == Some(tool) {
                state.open = None;
            }
        }
        let state = self.slot_mut(to);
        let fallback = if dev_tools {
            state.tools.len()
        } else {
            state
                .tools
                .iter()
                .rposition(|other| !other.is_dev())
                .map_or(0, |last| last + 1)
        };
        let raw_at = state
            .tools
            .iter()
            .enumerate()
            .filter(|(_, other)| dev_tools || !other.is_dev())
            .nth(at)
            .map_or(fallback, |(index, _)| index);
        state.tools.insert(raw_at, tool);
        if was_open {
            state.open = Some(tool);
            self.record_side(to);
        }
    }

    pub fn open_tool(&mut self, tool: Tool) {
        if !self.dev_tools_on() && tool.is_dev() {
            return;
        }
        self.slot_for(tool).open = Some(tool);
        if let Some(slot) = self.slot_of(tool) {
            self.record_side(slot);
        }
    }

    pub fn focus_pane(&mut self, pane: Pane) {
        if let Some(view) = pane.main_view() {
            if !self.dev_tools_on() && view.is_dev() {
                return;
            }
            self.set_view(view);
            self.modal = None;
        } else if let Some(tool) = pane.tool() {
            if !self.dev_tools_on() && tool.is_dev() {
                return;
            }
            self.open_tool(tool);
            self.modal = None;
        } else if pane.modal_size().is_some() {
            self.modal = Some(pane);
        } else if pane == Pane::Draft {
            self.draft = DraftState::Open;
            self.modal = None;
        } else {
            #[cfg(feature = "dev")]
            if let Some(window) = pane.standalone() {
                self.windows.retain(|open| *open != window);
                self.windows.push(window);
            }
        }
    }

    pub fn close_pane(&mut self, pane: Pane) {
        if self.modal == Some(pane) {
            self.modal = None;
        }
        #[cfg(feature = "dev")]
        if let Some(window) = pane.standalone() {
            self.windows.retain(|open| *open != window);
        }
        if pane == Pane::Draft {
            self.draft = DraftState::Closed;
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
                .any(|slot| self.open_in(slot) == Some(tool))
        } else if pane.modal_size().is_some() {
            self.modal == Some(pane)
        } else {
            #[cfg(feature = "dev")]
            if let Some(window) = pane.standalone() {
                return self.windows.contains(&window) || self.middle_pane() == pane;
            }
            self.middle_pane() == pane
        }
    }

    pub fn normalize(&mut self) {
        #[cfg(feature = "dev")]
        if self.version < 2 {
            let mut moved = Vec::new();
            let mut kept = Vec::new();
            for tool in self.right_bottom.tools.drain(..) {
                if tool.is_dev() {
                    moved.push(tool);
                } else {
                    kept.push(tool);
                }
            }
            self.right_bottom.tools = kept;
            self.right_top.tools.extend(moved);
            if self.right_bottom.open.is_some_and(Tool::is_dev) {
                let open = self.right_bottom.open.take();
                if self.right_top.open.is_none() {
                    self.right_top.open = open;
                }
            }
        }
        #[cfg(feature = "dev")]
        if self.version < 3 {
            let (dev, app): (Vec<Tool>, Vec<Tool>) =
                self.right_top.tools.drain(..).partition(|t| t.is_dev());
            self.right_top.tools = app;
            self.right_top.tools.extend(dev);
        }
        #[cfg(feature = "dev")]
        if self.version < 4 {
            let mut dedup = HashSet::new();
            for slot in Slot::ALL {
                let state = self.slot_mut(slot);
                state.tools.retain(|tool| dedup.insert(*tool));
                if let Some(open) = state.open {
                    if !state.tools.contains(&open) {
                        state.open = None;
                    }
                }
            }
            let present_dev: HashSet<Tool> = self
                .right_top
                .tools
                .iter()
                .copied()
                .filter(|tool| tool.is_dev())
                .collect();
            let app: Vec<Tool> = self
                .right_top
                .tools
                .iter()
                .copied()
                .filter(|tool| !tool.is_dev())
                .collect();
            let ordered_dev = Tool::DEFAULT_ORDER
                .into_iter()
                .filter(|tool| tool.is_dev() && present_dev.contains(tool));
            self.right_top.tools = app;
            self.right_top.tools.extend(ordered_dev);
        }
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
        for tool in Tool::DEFAULT_ORDER {
            if !seen.contains(&tool) {
                let default = tool.default_slot();
                if !tool.is_dev() && default == Slot::RightTop {
                    let at = self
                        .right_top
                        .tools
                        .iter()
                        .position(|other| other.is_dev())
                        .unwrap_or(self.right_top.tools.len());
                    self.right_top.tools.insert(at, tool);
                } else {
                    self.slot_mut(default).tools.push(tool);
                }
            }
        }
        #[cfg(not(feature = "plus"))]
        {
            self.view = MainView::Reviews;
        }
        #[cfg(feature = "plus")]
        if !self.dev_tools_on() && self.view.is_dev() {
            self.view = MainView::MyPrs;
        }
        self.version = Self::VERSION;
    }
}
