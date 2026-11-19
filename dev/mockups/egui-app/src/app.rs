// The window: the egui_tiles tree that holds every pane, its look, and the saving of its layout. The top bar, the icon
// bar and the status bar are outside the tree (bars.rs); the sidebar, list, detail and bottom tabs are inside it, so
// each can be dragged, split, tabbed or closed.
use crate::state::State;
use crate::theme;
use crate::{bottom, detail, list, sidebar};
use eframe::egui::{self, Ui, WidgetText};
use egui_tiles::{Container, SimplificationOptions, Tile, TileId, Tiles, Tree, UiResponse};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Every pane the window has
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Pane {
    Sidebar,
    List,
    Detail,
    Recent,
    Logs,
    Sessions,
}

impl Pane {
    pub const ALL: [Pane; 6] = [
        Pane::Sidebar,
        Pane::List,
        Pane::Detail,
        Pane::Recent,
        Pane::Logs,
        Pane::Sessions,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Pane::Sidebar => "Sidebar",
            Pane::List => "Pull requests",
            Pane::Detail => "Detail",
            Pane::Recent => "Recent",
            Pane::Logs => "Logs",
            Pane::Sessions => "Sessions",
        }
    }
}

fn tree_id() -> egui::Id {
    egui::Id::unique("prw_tree")
}

pub struct App {
    pub tree: Tree<Pane>,
    pub state: State,
    layout_file: Option<PathBuf>,
}

impl App {
    /// The window; its layout is read from `layout_file` when that holds one, else the default
    pub fn new(layout_file: Option<PathBuf>) -> Self {
        let saved = layout_file
            .as_ref()
            .and_then(|f| std::fs::read_to_string(f).ok());
        let tree = saved
            .and_then(|json| serde_json::from_str(&json).ok())
            .unwrap_or_else(default_tree);
        App {
            tree,
            state: State::new(),
            layout_file,
        }
    }

    pub fn reset_layout(&mut self) {
        self.tree = default_tree();
    }

    /// Writes the layout as JSON; a failure is ignored, as the window has nothing to say about it
    pub fn save_layout(&self) {
        let Some(file) = &self.layout_file else {
            return;
        };
        if let Some(dir) = file.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(json) = serde_json::to_string_pretty(&self.tree) {
            let _ = std::fs::write(file, json);
        }
    }

    /// Brings a closed pane back, next to the others
    pub fn show_pane(&mut self, pane: Pane) {
        if self.tree.tiles.find_pane(&pane).is_some() {
            return;
        }
        let Some(root) = self.tree.root() else {
            self.tree = Tree::new_tabs(tree_id(), vec![pane]);
            return;
        };
        let id = self.tree.tiles.insert_pane(pane);
        if let Some(Tile::Container(container)) = self.tree.tiles.get_mut(root) {
            container.add_child(id);
        }
    }

    /// Makes a pane the shown tab of its tab group, and its group visible
    pub fn focus_pane(&mut self, pane: Pane) {
        self.show_pane(pane);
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
        let mut behavior = Look {
            state: &mut self.state,
        };
        self.tree.ui(&mut behavior, ui);
    }
}

/// The first layout: sidebar | (list | detail) over the bottom tabs
pub fn default_tree() -> Tree<Pane> {
    let mut tiles = Tiles::default();
    let mut tabs = |panes: &[Pane]| {
        let ids = panes.iter().map(|p| tiles.insert_pane(*p)).collect();
        tiles.insert_tab_tile(ids)
    };
    let sidebar = tabs(&[Pane::Sidebar]);
    let list = tabs(&[Pane::List]);
    let detail = tabs(&[Pane::Detail]);
    let bottom = tabs(&[Pane::Recent, Pane::Logs, Pane::Sessions]);
    let top = tiles.insert_horizontal_tile(vec![list, detail]);
    let right = tiles.insert_vertical_tile(vec![top, bottom]);
    let root = tiles.insert_horizontal_tile(vec![sidebar, right]);
    share(&mut tiles, root, &[(sidebar, 1.0), (right, 5.0)]);
    share(&mut tiles, right, &[(top, 3.3), (bottom, 1.0)]);
    share(&mut tiles, top, &[(list, 3.0), (detail, 1.6)]);
    Tree::new(tree_id(), root, tiles)
}

fn share(tiles: &mut Tiles<Pane>, container: TileId, shares: &[(TileId, f32)]) {
    if let Some(Tile::Container(Container::Linear(linear))) = tiles.get_mut(container) {
        for (child, share) in shares {
            linear.shares.set_share(*child, *share);
        }
    }
}

/// How the tiles look and what each pane draws
struct Look<'a> {
    state: &'a mut State,
}

impl egui_tiles::Behavior<Pane> for Look<'_> {
    fn pane_ui(&mut self, ui: &mut Ui, _tile: TileId, pane: &mut Pane) -> UiResponse {
        let fill = if *pane == Pane::Sidebar {
            theme::SIDE
        } else {
            theme::BG
        };
        ui.painter().rect_filled(ui.max_rect(), 0.0, fill);
        match pane {
            Pane::Sidebar => sidebar::ui(ui, self.state),
            Pane::List => list::ui(ui, self.state),
            Pane::Detail => detail::ui(ui, self.state),
            Pane::Recent => bottom::recent(ui),
            Pane::Logs => bottom::logs(ui),
            Pane::Sessions => bottom::sessions(ui),
        }
        UiResponse::None
    }

    fn tab_title_for_pane(&mut self, pane: &Pane) -> WidgetText {
        match pane {
            Pane::Sidebar => self.state.sidebar.title().into(),
            other => other.title().into(),
        }
    }

    fn is_tab_closable(&self, _tiles: &Tiles<Pane>, _tile: TileId) -> bool {
        true
    }

    fn simplification_options(&self) -> SimplificationOptions {
        SimplificationOptions {
            all_panes_must_have_tabs: true,
            ..Default::default()
        }
    }

    fn tab_bar_height(&self, _style: &egui::Style) -> f32 {
        theme::TAB_BAR
    }

    fn gap_width(&self, _style: &egui::Style) -> f32 {
        1.0
    }

    fn tab_bar_color(&self, _visuals: &egui::Visuals) -> egui::Color32 {
        theme::BG
    }

    fn tab_bg_color(
        &self,
        _v: &egui::Visuals,
        _t: &Tiles<Pane>,
        _id: TileId,
        state: &egui_tiles::TabState,
    ) -> egui::Color32 {
        if state.active {
            theme::RAISED
        } else {
            egui::Color32::TRANSPARENT
        }
    }

    fn tab_outline_stroke(
        &self,
        _v: &egui::Visuals,
        _t: &Tiles<Pane>,
        _id: TileId,
        _s: &egui_tiles::TabState,
    ) -> egui::Stroke {
        egui::Stroke::NONE
    }

    fn tab_bar_hline_stroke(&self, _visuals: &egui::Visuals) -> egui::Stroke {
        egui::Stroke::new(1.0, theme::EDGE)
    }

    fn tab_text_color(
        &self,
        _v: &egui::Visuals,
        _t: &Tiles<Pane>,
        _id: TileId,
        state: &egui_tiles::TabState,
    ) -> egui::Color32 {
        if state.active {
            theme::TEXT
        } else {
            theme::MUTED
        }
    }

    fn resize_stroke(&self, _style: &egui::Style, state: egui_tiles::ResizeState) -> egui::Stroke {
        match state {
            egui_tiles::ResizeState::Idle => egui::Stroke::new(1.0, theme::EDGE),
            _ => egui::Stroke::new(2.0, theme::GREEN),
        }
    }
}
