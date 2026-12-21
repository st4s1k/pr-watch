use crate::prw::Prw;
use crate::toolfeed::{Feed, Presses, Said};
pub use prw_answers::undo::{UndoList, UndoRow};

#[derive(Default)]
pub struct UndoState {
    pub open: bool,
    pub feed: Feed<UndoList>,
    pub presses: Presses<String>,
    pub undone: bool,
}

const BACK: &str = "undo";

impl UndoState {
    pub fn open(&mut self, prw: &dyn Prw) {
        self.open = true;
        self.presses.forget(BACK);
        self.feed = Feed::default();
        self.feed.reread(|| prw.undo_list());
    }

    pub fn close(&mut self) {
        self.open = false;
    }

    pub fn undo(&mut self, mark: &str, prw: &dyn Prw) {
        let mark = mark.to_string();
        self.presses.send(BACK, || prw.undo_rollback(mark));
    }

    pub fn refused(&self) -> Option<&Said> {
        self.presses.said(BACK).filter(|said| !said.ok)
    }

    pub fn is_undoing(&self) -> bool {
        self.presses.is_flying(BACK)
    }

    pub fn is_reading(&self) -> bool {
        self.feed.is_busy()
    }

    pub fn poll(&mut self, prw: &dyn Prw) {
        self.feed.poll(|| prw.undo_list());
        for (_, result) in self.presses.poll() {
            if result.is_ok() {
                self.open = false;
                self.undone = true;
            } else {
                self.feed.reread(|| prw.undo_list());
            }
        }
    }
}
