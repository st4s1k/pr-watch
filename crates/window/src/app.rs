// The window: the egui_tiles tree that holds every pane, its kept layout, the keys and Check now. The top bar, the icon
// bar and the status bar are outside the tree (bars.rs); the sidebar, list, detail and bottom tabs are inside it, so each
// can be dragged, split, tabbed or closed.
use crate::bars::Bars;
use crate::keys::{Act, Keys};
use crate::layout::Layout;
use crate::list::ListAction;
use crate::look::Look;
use crate::myprs::MyPrs;
use crate::pane::Pane;
use crate::prw::Prw;
use crate::state::State;
use eframe::egui::{self, Context, Frame, Ui};
use egui_tiles::{Container, Tile, TileId, Tree};
use prw_ui::theme;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::Duration;

/// How often the window reads `/api/my-prs` from `prw serve`, in seconds.
const REFRESH_EVERY: f64 = 10.0;

/// How often the window wakes while a check or read is in flight.
const POLL_EVERY: Duration = Duration::from_millis(100);

pub struct App {
    pub tree: Tree<Pane>,
    pub state: State,
    /// What the status bar's left says of Check now: "Checking…", then the answer's words
    pub said: String,
    focused: Option<Pane>,
    layout: Layout,
    prw: Box<dyn Prw>,
    checking: Option<Receiver<String>>,
    reading: Option<Receiver<Result<MyPrs, String>>>,
    /// A post-check read waiting for an overlapping earlier read to finish.
    reread: bool,
}

impl App {
    /// The window; its layout is read from `layout` when that holds one, else the first layout is written there
    pub fn new(layout: PathBuf, prw: Box<dyn Prw>) -> Self {
        let (layout, tree) = Layout::open(layout);
        let mut app = App {
            tree,
            state: State::new(),
            said: String::new(),
            focused: None,
            layout,
            prw,
            checking: None,
            reading: None,
            reread: false,
        };
        app.read_my_prs();
        app
    }

    /// The whole window: the three bars, then the tiles in what is left
    pub fn show(&mut self, ui: &mut Ui) {
        let t = theme::tokens(ui.ctx());
        self.poll_check();
        self.poll_read(ui.ctx());
        for act in Keys::pressed(ui.ctx()) {
            self.act(act);
        }
        let mut bars = Bars { app: self };
        bars.top(ui);
        bars.status(ui);
        bars.icons(ui);
        egui::CentralPanel::default()
            .frame(Frame::new().fill(t.bg))
            .show(ui, |ui| self.tiles_ui(ui));
        self.schedule_repaint(ui.ctx());
        self.keep_layout();
    }

    /// Does what a key or a button says
    pub fn act(&mut self, act: Act) {
        match act {
            Act::CheckNow => self.check_now(),
            Act::NextTab => self.next_tab(),
            Act::Tab(n) => self.nth_tab(n),
        }
    }

    pub fn is_checking(&self) -> bool {
        self.checking.is_some()
    }

    /// Asks `prw` for a check of everything now. One at a time: a press while one runs does nothing.
    fn check_now(&mut self) {
        if self.is_checking() {
            return;
        }
        self.said = "Checking…".into();
        self.checking = Some(self.prw.check_now());
    }

    /// Takes the answer of Check now when it has come and triggers a fresh My PRs read
    fn poll_check(&mut self) {
        let Some(answer) = &self.checking else {
            return;
        };
        match answer.try_recv() {
            Ok(words) => {
                self.said = words;
                self.checking = None;
                self.read_my_prs_fresh();
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => {
                self.said = "Check now ended without an answer".into();
                self.checking = None;
            }
        }
    }

    /// Reads `/api/my-prs` from `prw serve`. One at a time: a second ask while one runs does nothing.
    pub fn read_my_prs(&mut self) {
        if self.reading.is_some() {
            return;
        }
        self.reading = Some(self.prw.my_prs());
    }

    /// Reads `/api/my-prs`, or queues one fresh read for as soon as an overlapping earlier read returns.
    fn read_my_prs_fresh(&mut self) {
        if self.reading.is_some() {
            self.reread = true;
            return;
        }
        self.reread = false;
        self.reading = Some(self.prw.my_prs());
    }

    /// Takes the answer of `/api/my-prs` when it arrives, and starts a periodic read every 10 s.
    /// A failed read keeps the last band and sets `state.read_failed`.
    fn poll_read(&mut self, ctx: &Context) {
        let now = ctx.input(|i| i.time);
        if let Some(answer) = &self.reading {
            match answer.try_recv() {
                Ok(Ok(data)) => {
                    self.state.my_prs = Some(data);
                    self.state.read_failed = None;
                    self.state.read_at = Some(now);
                    self.reading = None;
                }
                Ok(Err(why)) => {
                    self.state.read_failed = Some(why);
                    self.state.read_at = Some(now);
                    self.reading = None;
                }
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => {
                    self.state.read_failed = Some("Reading My PRs ended without an answer".into());
                    self.state.read_at = Some(now);
                    self.reading = None;
                }
            }
            if std::mem::take(&mut self.reread) {
                self.reading = Some(self.prw.my_prs());
            }
            return;
        }
        match self.state.read_at {
            Some(at) if REFRESH_EVERY - (now - at) > 0.0 => {}
            _ => self.read_my_prs(),
        }
    }

    /// Schedules the next frame while a check or read is in flight, or when the next 10 s refresh is due.
    fn schedule_repaint(&self, ctx: &Context) {
        if self.checking.is_some() || self.reading.is_some() {
            ctx.request_repaint_after(POLL_EVERY);
            return;
        }
        if let Some(at) = self.state.read_at {
            let now = ctx.input(|i| i.time);
            let left = (REFRESH_EVERY - (now - at)).max(0.0);
            ctx.request_repaint_after(Duration::from_secs_f64(left));
        }
    }

    /// The panes that are in the tree, in the order of `Pane::ALL`
    fn shown(&self) -> Vec<Pane> {
        Pane::ALL
            .into_iter()
            .filter(|pane| self.tree.tiles.find_pane(pane).is_some())
            .collect()
    }

    fn nth_tab(&mut self, n: u8) {
        let at = usize::from(n).checked_sub(1);
        if let Some(pane) = at.and_then(|at| self.shown().get(at).copied()) {
            self.focus_pane(pane);
        }
    }

    /// The panes of a tab group with two tabs or more, in tab order: the group of the pane last clicked or switched to,
    /// else the first such group. A pane alone in its group has no next tab, so it is never stepped through.
    fn tabs_to_step(&self) -> Vec<(TileId, Pane)> {
        let tiles = &self.tree.tiles;
        let group_of = |pane: &Pane| {
            let parent = tiles.parent_of(tiles.find_pane(pane)?)?;
            let Some(Tile::Container(Container::Tabs(tabs))) = tiles.get(parent) else {
                return None;
            };
            let panes: Vec<(TileId, Pane)> = tabs
                .children
                .iter()
                .filter_map(|id| match tiles.get(*id) {
                    Some(Tile::Pane(pane)) => Some((*id, *pane)),
                    _ => None,
                })
                .collect();
            (panes.len() > 1).then_some(panes)
        };
        self.focused
            .as_ref()
            .and_then(group_of)
            .or_else(|| self.shown().iter().find_map(group_of))
            .unwrap_or_default()
    }

    /// Ctrl+Tab: the tab after the shown one in the group, wrapping round
    fn next_tab(&mut self) {
        let group = self.tabs_to_step();
        let at = group
            .iter()
            .position(|(id, _)| self.tree.active_tiles().contains(id));
        let next = group.get(at.map_or(0, |at| (at + 1) % group.len()));
        if let Some((_, pane)) = next.copied() {
            self.focus_pane(pane);
        }
    }

    pub fn reset_layout(&mut self) {
        self.tree = Layout::default_tree();
    }

    /// Writes the layout when it changed; every frame ends with it, and so does the window
    pub fn keep_layout(&mut self) {
        self.layout.keep(&self.tree);
    }

    /// Brings a closed pane back. `Pane::UiKit` opens as a tab in the main pane's tab group when one is present so its
    /// index and page have room; otherwise a linear root gives it half the window instead of a narrow strip.
    pub fn show_pane(&mut self, pane: Pane) {
        if self.tree.tiles.find_pane(&pane).is_some() {
            return;
        }
        let Some(root) = self.tree.root() else {
            self.tree = Tree::new_tabs(Layout::tree_id(), vec![pane]);
            return;
        };
        if pane == Pane::UiKit {
            let host = [Pane::List, Pane::Detail].into_iter().find_map(|anchor| {
                let anchor_id = self.tree.tiles.find_pane(&anchor)?;
                let parent = self.tree.tiles.parent_of(anchor_id)?;
                matches!(
                    self.tree.tiles.get(parent),
                    Some(Tile::Container(Container::Tabs(_)))
                )
                .then_some(parent)
            });
            if let Some(tabs_id) = host {
                let id = self.tree.tiles.insert_pane(pane);
                if let Some(Tile::Container(Container::Tabs(tabs))) =
                    self.tree.tiles.get_mut(tabs_id)
                {
                    tabs.add_child(id);
                    return;
                }
            }
        }
        let id = self.tree.tiles.insert_pane(pane);
        let root_is_linear = matches!(
            self.tree.tiles.get(root),
            Some(Tile::Container(Container::Linear(_)))
        );
        let child = if root_is_linear {
            self.tree.tiles.insert_tab_tile(vec![id])
        } else {
            id
        };
        if let Some(Tile::Container(container)) = self.tree.tiles.get_mut(root) {
            match container {
                Container::Linear(linear) => {
                    let share = if pane == Pane::UiKit {
                        linear
                            .children
                            .iter()
                            .map(|c| linear.shares[*c])
                            .sum::<f32>()
                            .max(1.0)
                    } else {
                        1.0
                    };
                    linear.add_child(child);
                    linear.shares.set_share(child, share);
                }
                _ => container.add_child(child),
            }
        }
    }

    /// Makes a pane the shown tab of its tab group, and its group visible
    pub fn focus_pane(&mut self, pane: Pane) {
        self.show_pane(pane);
        self.focused = Some(pane);
        self.tree
            .make_active(|_, tile| matches!(tile, Tile::Pane(p) if *p == pane));
        if let Some(id) = self.tree.tiles.find_pane(&pane) {
            if let Some(parent) = self.tree.tiles.parent_of(id) {
                self.tree.tiles.set_visible(parent, true);
            }
        }
    }

    /// Hides or shows the bottom tabs (the tab group that holds Recent)
    pub fn toggle_bottom(&mut self) {
        let group = self
            .tree
            .tiles
            .find_pane(&Pane::Recent)
            .and_then(|id| self.tree.tiles.parent_of(id));
        match group {
            Some(group) => self.tree.tiles.toggle_visibility(group),
            None => self.show_pane(Pane::Recent),
        }
    }

    /// The panes, drawn
    pub fn tiles_ui(&mut self, ui: &mut Ui) {
        let mut look = Look {
            state: &mut self.state,
            focused: &mut self.focused,
            t: theme::tokens(ui.ctx()),
            action: None,
        };
        self.tree.ui(&mut look, ui);
        match look.action {
            Some(ListAction::Refresh) => self.read_my_prs(),
            Some(ListAction::CheckNow) => self.act(Act::CheckNow),
            None => {}
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }

    fn on_exit(&mut self) {
        self.keep_layout();
    }
}
