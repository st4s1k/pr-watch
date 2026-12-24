use crate::asked::Asked;
use crate::look::Look;
use crate::mainview::MainView;
use crate::modalhost::ModalHost;
use crate::pane::Pane;
use crate::panelsizes::PanelSizes;
use crate::slot::Slot;
use crate::slotpanels::SlotPanels;
use crate::slotstate::SlotState;
#[cfg(feature = "dev")]
use crate::standalone::Standalone;
use crate::state::State;
use crate::tool::Tool;
use crate::tooldrag::ToolDrag;
#[cfg(feature = "dev")]
use crate::windowhosts::WindowHosts;
use eframe::egui::{Rect, Ui};
use prw_ui::theme;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum DraftState {
    #[default]
    Closed,
    Open,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum SideFit {
    #[default]
    Both,
    One,
    Fill,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TabTarget {
    View(MainView),
    Pane(Pane),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum ChatTabSide {
    #[default]
    Top,
    Left,
    Right,
}

impl ChatTabSide {
    pub const ALL: [ChatTabSide; 3] = [ChatTabSide::Top, ChatTabSide::Left, ChatTabSide::Right];

    pub fn label(self) -> &'static str {
        match self {
            ChatTabSide::Top => "Top",
            ChatTabSide::Left => "Left",
            ChatTabSide::Right => "Right",
        }
    }

    pub fn icon(self) -> prw_ui::icons::Icon {
        match self {
            ChatTabSide::Top => prw_ui::icons::Icon::TabsTop,
            ChatTabSide::Left => prw_ui::icons::Icon::TabsLeft,
            ChatTabSide::Right => prw_ui::icons::Icon::TabsRight,
        }
    }

    pub fn clamp_width(width: f32) -> f32 {
        if width.is_finite() {
            width.clamp(theme::TAB_RAIL_MIN, theme::TAB_RAIL_MAX)
        } else {
            theme::TAB_RAIL_WIDTH
        }
    }

    pub fn max_width(pane_width: f32) -> f32 {
        (pane_width - theme::CHAT_THREAD_MIN).clamp(theme::TAB_RAIL_MIN, theme::TAB_RAIL_MAX)
    }

    pub fn fit_width(width: f32, pane_width: f32) -> f32 {
        Self::clamp_width(width).min(Self::max_width(pane_width))
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct FrameLayout {
    #[serde(default)]
    pub version: u32,
    pub view: MainView,
    #[serde(default)]
    pub sizes: PanelSizes,
    #[serde(default)]
    pub chat_tabs: ChatTabSide,
    #[serde(default = "FrameLayout::default_chat_tab_width")]
    pub chat_tab_width: f32,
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
    #[serde(skip)]
    pub side_fit: SideFit,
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
            chat_tabs: ChatTabSide::Top,
            chat_tab_width: theme::TAB_RAIL_WIDTH,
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
            side_fit: SideFit::Both,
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

    fn default_chat_tab_width() -> f32 {
        theme::TAB_RAIL_WIDTH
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

    pub fn has_windows(&self) -> bool {
        #[cfg(feature = "dev")]
        {
            !self.windows.is_empty()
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
        let shown = self.on_screen(tool.pane());
        let opened = {
            let state = self.slot_for(tool);
            if shown && state.open == Some(tool) {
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
            if let Some(tool) = self.filling_side() {
                self.close_pane(tool.pane());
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
            if let Some(tool) = self.filling_side() {
                self.close_pane(tool.pane());
            }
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

    pub fn hidden_side(&self) -> Option<Slot> {
        if self.side_fit == SideFit::Both {
            return None;
        }
        if self.open_in(Slot::LeftTop).is_some() && self.open_in(Slot::RightTop).is_some() {
            if self.last_opened_side == Some(Slot::LeftTop) {
                Some(Slot::RightTop)
            } else {
                Some(Slot::LeftTop)
            }
        } else {
            None
        }
    }

    pub fn shown_in(&self, slot: Slot) -> Option<Tool> {
        if self.hidden_side() == Some(slot) {
            None
        } else {
            self.open_in(slot)
        }
    }

    pub fn filling_side(&self) -> Option<Tool> {
        if self.side_fit != SideFit::Fill {
            return None;
        }
        self.shown_in(Slot::LeftTop)
            .or_else(|| self.shown_in(Slot::RightTop))
    }

    pub fn on_screen(&self, pane: Pane) -> bool {
        if let Some(tool) = pane.tool() {
            Slot::ALL
                .into_iter()
                .any(|slot| self.shown_in(slot) == Some(tool))
        } else if pane.modal_size().is_some() {
            self.modal == Some(pane)
        } else {
            #[cfg(feature = "dev")]
            if let Some(window) = pane.standalone() {
                return self.windows.contains(&window)
                    || (self.filling_side().is_none() && self.middle_pane() == pane);
            }
            self.filling_side().is_none() && self.middle_pane() == pane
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
        self.chat_tab_width = ChatTabSide::clamp_width(self.chat_tab_width);
        self.version = Self::VERSION;
    }

    pub fn nth_tab(&mut self, focused: &mut Option<Pane>, n: u8, jira_signed_in: bool) {
        match self.nth_tab_target(n, jira_signed_in) {
            Some(TabTarget::View(view)) => {
                self.set_view_focused(focused, view);
                self.modal = None;
            }
            Some(TabTarget::Pane(pane)) => self.focus_pane_focused(focused, pane),
            None => {}
        }
    }

    pub fn next_tab(&mut self, focused: &mut Option<Pane>, jira_signed_in: bool) {
        match self.next_tab_target(*focused, jira_signed_in) {
            TabTarget::View(view) => self.set_view_focused(focused, view),
            TabTarget::Pane(pane) => self.focus_pane_focused(focused, pane),
        }
    }

    pub fn set_view_focused(&mut self, focused: &mut Option<Pane>, view: MainView) {
        self.set_view(view);
        if self.view == view {
            *focused = Some(view.pane());
        }
    }

    pub fn toggle_tool_focused(&mut self, focused: &mut Option<Pane>, tool: Tool) {
        self.toggle_tool(tool);
        if self.on_screen(tool.pane()) {
            *focused = Some(tool.pane());
        } else if *focused == Some(tool.pane()) {
            *focused = None;
        }
    }

    pub fn focus_pane_focused(&mut self, focused: &mut Option<Pane>, pane: Pane) {
        self.focus_pane(pane);
        if self.on_screen(pane) {
            *focused = Some(pane);
        }
    }

    pub fn close_pane_focused(&mut self, focused: &mut Option<Pane>, pane: Pane) -> bool {
        let was_modal = self.modal == Some(pane);
        self.close_pane(pane);
        if *focused == Some(pane) {
            *focused = None;
        }
        was_modal
    }

    pub fn nth_tab_target(&self, n: u8, jira_signed_in: bool) -> Option<TabTarget> {
        let at = usize::from(n).checked_sub(1)?;
        let dev_tools = self.dev_tools_on();
        let views = MainView::shown(jira_signed_in, dev_tools);
        if let Some(&view) = views.get(at) {
            return Some(TabTarget::View(view));
        }
        let mut rest = at - views.len();
        for slot in Slot::ALL {
            for &tool in &self.slot(slot).tools {
                if dev_tools || !tool.is_dev() {
                    if rest == 0 {
                        return Some(TabTarget::Pane(tool.pane()));
                    }
                    rest -= 1;
                }
            }
        }
        None
    }

    pub fn next_tab_target(&self, focused: Option<Pane>, jira_signed_in: bool) -> TabTarget {
        let dev_tools = self.dev_tools_on();
        if let Some(tool) = focused.and_then(Pane::tool) {
            if let Some(slot) = self.slot_of(tool) {
                let tools: Vec<Tool> = self
                    .slot(slot)
                    .tools
                    .iter()
                    .copied()
                    .filter(|t| dev_tools || !t.is_dev())
                    .collect();
                if tools.len() > 1 {
                    let at = tools.iter().position(|t| *t == tool).unwrap_or(0);
                    return TabTarget::Pane(tools[(at + 1) % tools.len()].pane());
                }
            }
        }
        let views = MainView::shown(jira_signed_in, dev_tools);
        let at = views.iter().position(|v| *v == self.view).unwrap_or(0);
        TabTarget::View(views[(at + 1) % views.len()])
    }

    pub fn drop_tool(&mut self, tool_drag: &mut ToolDrag, ui: &Ui) {
        let area = ui.available_rect_before_wrap();
        let held = tool_drag.held();
        let zone = |slot: Slot| {
            let shown = |other: Slot| {
                other == slot || (self.open_in(other).is_some() && self.open_in(other) != held)
            };
            self.sizes.zone(slot, area, shown)
        };
        if let Some((tool, slot, at)) = tool_drag.frame(ui.ctx(), zone) {
            self.move_tool(tool, slot, at);
        }
    }

    pub fn draw_frame(
        &mut self,
        ui: &mut Ui,
        state: &mut State,
        focused: &mut Option<Pane>,
        pane_rects: &mut HashMap<Pane, Rect>,
    ) -> (Asked, Option<Pane>) {
        let avail = ui.available_width();
        self.side_fit = if avail < theme::CENTER_MIN + 2.0 * theme::SIDE_MIN {
            SideFit::One
        } else {
            SideFit::Both
        };
        let kept_side = self
            .shown_in(Slot::LeftTop)
            .or_else(|| self.shown_in(Slot::RightTop));
        let need = kept_side.map_or(theme::SIDE_MIN, |tool| {
            Look::title_need(ui.ctx(), tool.pane()).max(theme::SIDE_MIN)
        });
        if avail < theme::CENTER_MIN + need {
            self.side_fit = SideFit::Fill;
        }
        if let Some(pane) = *focused {
            if !self.on_screen(pane) {
                *focused = None;
            }
        }
        state.settings.begin_frame();
        pane_rects.clear();
        let tabs = crate::keys::TabNames::of(self, state.jira_signed_in);
        let mut look = Look {
            state,
            focused,
            pane_rects,
            asked: Asked::default(),
            view: self.view,
            tabs,
            draft_on: self.on_screen(Pane::Draft),
            chat_tabs: self.chat_tabs,
            chat_tab_width: self.chat_tab_width,
        };
        let drawn = SlotPanels {
            frame: self,
            look: &mut look,
        }
        .draw(ui);
        let close_modal = self
            .modal
            .filter(|&pane| ModalHost::show(ui.ctx(), pane, &mut look));
        #[cfg(feature = "dev")]
        WindowHosts::draw(ui.ctx(), &mut self.windows, &mut look);
        let asked = look.asked;
        self.sizes = drawn.sizes;
        if let Some(tool) = drawn.close_tool {
            self.toggle_tool_focused(focused, tool);
        }
        (asked, close_modal)
    }
}
