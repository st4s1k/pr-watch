use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use prw_core::log;
use prw_store::check::{AutoBranch, AutoWork, Round};
use prw_store::keep;
use prw_store::store::{AsRx, WriteStamp};
use prw_types::failure::{usage, Failure};

use crate::engine::PR;
use crate::look::Look;
use crate::picture::Picture;

thread_local! {
    static TOTAL_PARSES: Cell<usize> = const { Cell::new(0) };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct BuiltKey {
    pub stamp: WriteStamp,
    pub working: bool,
    pub auto_work: AutoWork,
    pub auto_branch: AutoBranch,
    pub review_max_lines: Option<u32>,
}

pub(crate) struct BuiltPicture {
    pub picture: Rc<Picture>,
    pub key: BuiltKey,
    pub waiting_first_check: bool,
}

#[derive(Default)]
struct ShelfState {
    rows: HashMap<String, Option<Rc<Picture>>>,
    built: HashMap<String, BuiltPicture>,
    logged_unreadable: HashSet<String>,
    parses: usize,
    builds: usize,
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
        let mut state = self.state.borrow_mut();
        state.rows.insert(key.to_string(), Some(Rc::new(picture)));
        state.built.remove(key);
    }

    pub fn forget(&self, key: &str) {
        let mut state = self.state.borrow_mut();
        state.rows.remove(key);
        state.built.remove(key);
    }

    pub(crate) fn get_built(
        &self,
        key: &str,
        built_key: BuiltKey,
        now: i64,
    ) -> Option<Rc<Picture>> {
        let state = self.state.borrow();
        let found = state.built.get(key)?;
        if found.key == built_key
            && found.waiting_first_check == Look::waiting_first_check(&found.picture, now)
        {
            return Some(Rc::clone(&found.picture));
        }
        None
    }

    pub(crate) fn keep_built(&self, key: &str, entry: BuiltPicture) {
        self.state.borrow_mut().built.insert(key.to_string(), entry);
    }

    pub fn parses(&self) -> usize {
        self.state.borrow().parses
    }

    pub fn total_parses() -> usize {
        TOTAL_PARSES.get()
    }

    pub fn reset_total_parses() {
        TOTAL_PARSES.set(0);
    }

    pub fn builds(&self) -> usize {
        self.state.borrow().builds
    }

    pub(crate) fn record_build(&self) {
        self.state.borrow_mut().builds += 1;
    }

    pub fn unread(about: &str) -> String {
        format!("PR Watch cannot read what it stored about {about}; the next check reads it again")
    }

    fn unreadable(&self, key: &str, why: &serde_json::Error) -> Failure {
        if self
            .state
            .borrow_mut()
            .logged_unreadable
            .insert(key.to_string())
        {
            log::action(&format!(
                "the stored picture of {key} is not readable: {why}"
            ));
        }
        usage(PictureShelf::unread(key))
    }

    fn read(&self, conn: &impl AsRx, key: &str) -> Result<Option<Rc<Picture>>, Failure> {
        let Some(facts) = keep::Keep::on(conn).picture(PR, key)? else {
            return Ok(None);
        };
        let picture: Picture =
            serde_json::from_str(&facts).map_err(|why| self.unreadable(key, &why))?;
        self.state.borrow_mut().parses += 1;
        TOTAL_PARSES.set(TOTAL_PARSES.get() + 1);
        Ok(Some(Rc::new(picture)))
    }
}

#[cfg(test)]
#[path = "tests/pictureshelf.rs"]
mod tests;
