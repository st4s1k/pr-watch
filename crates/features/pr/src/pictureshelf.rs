use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use prw_store::check::Round;
use prw_store::keep;
use prw_store::store::AsRx;
use prw_types::failure::{usage, Failure};

use crate::engine::PR;
use crate::picture::Picture;

thread_local! {
    static TOTAL_PARSES: Cell<usize> = const { Cell::new(0) };
}

#[derive(Default)]
struct ShelfState {
    rows: HashMap<String, Option<Rc<Picture>>>,
    parses: usize,
}

#[derive(Clone, Default)]
pub struct PictureShelf {
    state: Rc<RefCell<ShelfState>>,
}

impl PictureShelf {
    pub fn new() -> PictureShelf {
        PictureShelf::default()
    }

    pub fn from_round(round: &Round) -> PictureShelf {
        round
            .pictures
            .downcast_ref::<PictureShelf>()
            .cloned()
            .unwrap_or_default()
    }

    pub fn get(&self, conn: &impl AsRx, key: &str) -> Result<Option<Rc<Picture>>, Failure> {
        if let Some(found) = self.state.borrow().rows.get(key) {
            return Ok(found.clone());
        }
        let loaded = self.read(conn, key)?;
        self.state
            .borrow_mut()
            .rows
            .insert(key.to_string(), loaded.clone());
        Ok(loaded)
    }

    pub fn kept(&self, conn: &impl AsRx, key: &str) -> Option<Rc<Picture>> {
        self.get(conn, key).ok().flatten()
    }

    pub fn fresh(&self, conn: &impl AsRx, key: &str) -> Result<Option<Rc<Picture>>, Failure> {
        let loaded = self.read(conn, key)?;
        self.state
            .borrow_mut()
            .rows
            .insert(key.to_string(), loaded.clone());
        Ok(loaded)
    }

    pub fn replace(&self, key: &str, picture: Picture) {
        self.state
            .borrow_mut()
            .rows
            .insert(key.to_string(), Some(Rc::new(picture)));
    }

    pub fn forget(&self, key: &str) {
        self.state.borrow_mut().rows.remove(key);
    }

    pub fn parses(&self) -> usize {
        self.state.borrow().parses
    }

    pub fn reset_parses(&self) {
        self.state.borrow_mut().parses = 0;
    }

    pub fn total_parses() -> usize {
        TOTAL_PARSES.get()
    }

    pub fn reset_total_parses() {
        TOTAL_PARSES.set(0);
    }

    fn read(&self, conn: &impl AsRx, key: &str) -> Result<Option<Rc<Picture>>, Failure> {
        let Some(facts) = keep::Keep::on(conn).picture(PR, key)? else {
            return Ok(None);
        };
        let picture: Picture = serde_json::from_str(&facts)
            .map_err(|why| usage(format!("the picture of {key} is not readable: {why}")))?;
        self.state.borrow_mut().parses += 1;
        TOTAL_PARSES.set(TOTAL_PARSES.get() + 1);
        Ok(Some(Rc::new(picture)))
    }
}
