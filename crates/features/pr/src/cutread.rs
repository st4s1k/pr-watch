use prw_core::state::State;
use prw_store::door::Kept;
use prw_store::keep::Keep;
use prw_store::store::Db;
use prw_types::failure::Failure;
use prw_types::prkey::PrKey;

use crate::call;
use crate::picture::Picture;
use crate::pr::Pr;

const CUT_READ: &str = "cut-read";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CutRead {
    pub pr: PrKey,
    pub why: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum CutHold {
    #[default]
    Nothing,
    Merge(String),
    CallOver,
}

impl CutHold {
    pub fn of(conn: &Db, key: &str, kept: &Kept) -> Result<CutHold, Failure> {
        let hold = match Pr::parse(&kept.state) {
            Some(Pr::Merging) => CutRead::why_of(conn, key)?.map(CutHold::Merge),
            Some(Pr::YourCall) if call::for_a_cut_read(&kept.why) => CutRead::why_of(conn, key)?
                .is_none()
                .then_some(CutHold::CallOver),
            _ => None,
        };
        Ok(hold.unwrap_or_default())
    }

    pub fn of_merge(&self) -> Option<&str> {
        match self {
            CutHold::Merge(why) => Some(why),
            CutHold::Nothing | CutHold::CallOver => None,
        }
    }
}

impl CutRead {
    pub fn why_of(conn: &Db, key: &str) -> Result<Option<String>, Failure> {
        Keep::on(conn).note_get(CUT_READ, key)
    }

    pub fn keep(&self, conn: &Db) -> Result<(), Failure> {
        let key = self.pr.to_string();
        if Self::why_of(conn, &key)?.as_ref() == Some(&self.why) {
            return Ok(());
        }
        Keep::on(conn).note_put(CUT_READ, &key, &self.why)
    }

    pub fn forget_read_whole(conn: &Db, found: &[Picture]) -> Result<(), Failure> {
        for (key, _) in Keep::on(conn).notes(CUT_READ)? {
            if found.iter().any(|picture| picture.key == key) {
                Keep::on(conn).note_del(CUT_READ, &key)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "tests/cutread.rs"]
mod tests;
