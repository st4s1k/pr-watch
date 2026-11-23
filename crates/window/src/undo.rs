// Undo last save: the list of what the undo would change back (`GET /api/settings/undo`, worded by `prw`: each line its section,
// its setting, the value now and the one it goes back to), and the undo itself (`POST /api/config/rollback`), which `prw` does
// only while the files are as the list showed them (`mark`).
use crate::myprs::null_default;
use crate::prw::Prw;
use crate::toolfeed::{Feed, Presses, Said};
use serde::Deserialize;
use serde_json::json;

/// One line of the list.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct UndoRow {
    pub section: String,
    pub label: String,
    pub what: String,
    pub key: String,
}

/// What the undo would do: its lines, when and by what the save was made, and why there is nothing to undo.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct UndoList {
    #[serde(deserialize_with = "null_default")]
    pub rows: Vec<UndoRow>,
    #[serde(deserialize_with = "null_default")]
    pub at: String,
    #[serde(deserialize_with = "null_default")]
    pub by: String,
    /// What the files were when the list was made: sent back with the undo.
    #[serde(deserialize_with = "null_default")]
    pub mark: String,
    /// Why config.json does not read now, or "".
    #[serde(deserialize_with = "null_default")]
    pub broken: String,
    #[serde(deserialize_with = "null_default")]
    pub why: String,
}

impl UndoList {
    /// Whether there is something to put back.
    pub fn can(&self) -> bool {
        !self.rows.is_empty() || !self.broken.is_empty()
    }
}

/// The dialog while it is open: the list, once read, and the undo in flight.
#[derive(Default)]
pub struct UndoState {
    pub open: bool,
    pub feed: Feed<UndoList>,
    pub presses: Presses,
    /// Set for a frame when the undo was done: Settings reads again.
    pub undone: bool,
}

const LIST: &str = "/api/settings/undo";
const BACK: &str = "undo";

impl UndoState {
    /// Undo last save pressed: opens the dialog and reads the list.
    pub fn open(&mut self, prw: &dyn Prw) {
        self.open = true;
        self.presses.forget(BACK);
        self.feed = Feed::default();
        self.feed.reread(|| prw.tool_read(LIST.into()));
    }

    pub fn close(&mut self) {
        self.open = false;
    }

    /// Undo these changes: `prw` puts the version before the last save back.
    pub fn undo(&mut self, mark: &str, prw: &dyn Prw) {
        let body = json!({"mark": mark});
        self.presses
            .send(BACK, || prw.tool_post("/api/config/rollback".into(), body));
    }

    pub fn is_busy(&self) -> bool {
        self.feed.is_busy() || self.presses.is_busy()
    }

    /// Why the undo was refused.
    pub fn refused(&self) -> Option<&Said> {
        self.presses.said(BACK).filter(|said| !said.ok)
    }

    pub fn is_undoing(&self) -> bool {
        self.presses.is_flying(BACK)
    }

    /// Takes the answers that came; an undo that was done closes the dialog.
    pub fn poll(&mut self, prw: &dyn Prw) {
        self.feed.poll(|| prw.tool_read(LIST.into()));
        for (_, told) in self.presses.poll() {
            if told.ok {
                self.open = false;
                self.undone = true;
            }
        }
    }
}
