// The layout of the panes: the first one, and the file that keeps it. The tree is written at each change and read back at
// start. A file that cannot be read gives the first layout and is replaced by it.
use crate::pane::Pane;
use eframe::egui::Id;
use egui_tiles::{Container, Tile, TileId, Tiles, Tree};
use serde_json::Value;
use std::path::PathBuf;

/// The file the layout is kept in, and what is on it now
pub struct Layout {
    file: PathBuf,
    kept: Value,
}

impl Layout {
    /// The layout kept in `file`, with the tree it holds. A file that is missing or does not parse gives the first
    /// layout, written over it at once.
    pub fn open(file: PathBuf) -> (Layout, Tree<Pane>) {
        let read = std::fs::read_to_string(&file)
            .ok()
            .and_then(|json| serde_json::from_str::<Tree<Pane>>(&json).ok());
        let mut layout = Layout {
            file,
            kept: Value::Null,
        };
        let tree = match read {
            Some(tree) => {
                layout.kept = Self::value(&tree);
                tree
            }
            None => {
                let tree = Self::default_tree();
                layout.keep(&tree);
                tree
            }
        };
        (layout, tree)
    }

    /// The tree as a value: the same for the same layout, whatever order its tiles are held in
    fn value(tree: &Tree<Pane>) -> Value {
        serde_json::to_value(tree).unwrap_or_default()
    }

    /// Writes the tree when it is not the one on the file. A failure is ignored: the window has nothing to say about it,
    /// and the next change tries again.
    pub fn keep(&mut self, tree: &Tree<Pane>) {
        let now = Self::value(tree);
        if now == self.kept {
            return;
        }
        if self.replace_file(&now.to_string()).is_ok() {
            self.kept = now;
        }
    }

    /// Puts `json` on the file whole: written to a file of this process's own (two windows never share one), then moved over
    /// the layout file in one step. A reader sees the old layout or the new one, never half of either; with two windows
    /// open the last one to write stays.
    fn replace_file(&self, json: &str) -> std::io::Result<()> {
        if let Some(dir) = self.file.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let mut own = self.file.clone().into_os_string();
        own.push(format!(".{}.tmp", std::process::id()));
        let own = PathBuf::from(own);
        let moved = std::fs::write(&own, json).and_then(|()| std::fs::rename(&own, &self.file));
        if moved.is_err() {
            let _ = std::fs::remove_file(&own);
        }
        moved
    }

    pub fn tree_id() -> Id {
        Id::unique("prw_tree")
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
        Self::share(&mut tiles, root, &[(sidebar, 1.0), (right, 5.0)]);
        Self::share(&mut tiles, right, &[(top, 3.3), (bottom, 1.0)]);
        Self::share(&mut tiles, top, &[(list, 3.0), (detail, 1.6)]);
        Tree::new(Self::tree_id(), root, tiles)
    }

    fn share(tiles: &mut Tiles<Pane>, container: TileId, shares: &[(TileId, f32)]) {
        if let Some(Tile::Container(Container::Linear(linear))) = tiles.get_mut(container) {
            for (child, share) in shares {
                linear.shares.set_share(*child, *share);
            }
        }
    }
}
