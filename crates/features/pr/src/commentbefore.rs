use prw_store::keep;
use prw_store::store::Connection;
use prw_types::failure::{usage, Failure};
use prw_types::prkey::PrKey;
use serde::{Deserialize, Serialize};

use crate::picture::Picture;

const KIND: &str = "comment-before";

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct Before {
    pub mark: u32,
    pub review: bool,
    pub body: String,
    pub wrote: String,
    pub shown: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct Kept {
    pub last: u32,
    pub edits: Vec<Before>,
}

pub struct CommentBefore<'a> {
    pub pr: &'a PrKey,
    pub id: &'a str,
}

impl CommentBefore<'_> {
    fn name(&self) -> String {
        format!("{}/{}", self.pr, self.id)
    }

    pub fn keep(&self, conn: &Connection, kept: &Kept) -> Result<(), Failure> {
        let text = serde_json::to_string(kept).map_err(|why| usage(format!("{KIND}: {why}")))?;
        keep::Keep::on(conn).note_put(KIND, &self.name(), &text)
    }

    pub fn get(&self, conn: &Connection) -> Result<Kept, Failure> {
        keep::Keep::on(conn)
            .note_get(KIND, &self.name())?
            .map_or_else(
                || Ok(Kept::default()),
                |text| {
                    serde_json::from_str(&text)
                        .map_err(|why| usage(format!("{KIND} of {}: {why}", self.name())))
                },
            )
    }

    pub fn shown(&self, conn: &Connection, mark: u32) -> Result<(), Failure> {
        let mut kept = self.get(conn)?;
        for edit in kept.edits.iter_mut().filter(|edit| edit.mark == mark) {
            edit.shown = true;
        }
        self.keep(conn, &kept)
    }

    pub fn forget_closed(conn: &Connection, picture: &Picture) -> Result<(), Failure> {
        if !(picture.merged || picture.closed) {
            return Ok(());
        }
        keep::Keep::on(conn).note_del_under(KIND, &format!("{}/", picture.key))
    }
}

#[cfg(test)]
#[path = "tests/commentbefore.rs"]
mod tests;
