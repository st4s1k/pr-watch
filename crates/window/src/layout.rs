// The layout of the panes: the first one, and the file that keeps it. The tree and what is open (the folds) are written at
// each change and read back at start. A file that holds only the tree reads as no folds; a file that cannot be read gives
// the first layout, with no folds, and is replaced by it.
use crate::folds::Folds;
use crate::pane::Pane;
use eframe::egui::Id;
use egui_tiles::{Container, Tile, TileId, Tiles, Tree};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::PathBuf;

/// The folds of a layout file, read apart from its tree
#[derive(Deserialize)]
struct Kept {
    #[serde(default)]
    folds: Folds,
}

#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum Slot {
    Known(Pane),
    Unknown(String),
}

/// The file the layout is kept in, and what is on it now
pub struct Layout {
    file: PathBuf,
    kept: Value,
}

impl Layout {
    fn tree_of(json: &str) -> Option<Tree<Pane>> {
        let mut tree = serde_json::from_str::<Tree<Slot>>(json).ok()?;
        let lacking: Vec<TileId> = tree
            .tiles
            .iter()
            .filter(|(_, tile)| matches!(tile, Tile::Pane(Slot::Unknown(_))))
            .map(|(id, _)| *id)
            .collect();
        for id in lacking {
            tree.remove_recursively(id);
        }
        serde_json::from_value(serde_json::to_value(&tree).ok()?).ok()
    }

    /// The layout kept in `file`, with the tree and the folds it holds. A file that is missing or does not parse gives the
    /// first layout and no folds, written over it at once.
    pub fn open(file: PathBuf) -> (Layout, Tree<Pane>, Folds) {
        let read = std::fs::read_to_string(&file).ok().and_then(|json| {
            let tree = Self::tree_of(&json)?;
            let folds = serde_json::from_str::<Kept>(&json).map(|kept| kept.folds);
            Some((tree, folds.unwrap_or_default()))
        });
        let mut layout = Layout {
            file,
            kept: Value::Null,
        };
        let (tree, folds) = match read {
            Some((tree, folds)) => {
                layout.kept = Self::value(&tree, &folds);
                (tree, folds)
            }
            None => {
                let tree = Self::default_tree();
                let folds = Folds::default();
                layout.keep(&tree, &folds);
                (tree, folds)
            }
        };
        (layout, tree, folds)
    }

    /// The tree and the folds as a value: the same for the same layout, whatever order its tiles are held in. The folds
    /// sit beside the tree's own fields, under `folds`.
    fn value(tree: &Tree<Pane>, folds: &Folds) -> Value {
        let mut value = serde_json::to_value(tree).unwrap_or_default();
        if let Value::Object(fields) = &mut value {
            fields.insert(
                "folds".into(),
                serde_json::to_value(folds).unwrap_or_default(),
            );
        }
        value
    }

    /// Writes the tree and the folds when they are not the ones on the file. A failure is ignored: the window has nothing
    /// to say about it, and the next change tries again.
    pub fn keep(&mut self, tree: &Tree<Pane>, folds: &Folds) {
        let now = Self::value(tree, folds);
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
