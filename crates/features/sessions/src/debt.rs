use prw_core::log;
use prw_store::keep::{self, Keep};
use prw_store::store::{AsRx, Db, Tx};
use prw_types::{clock, SessionId};
use serde::{Deserialize, Serialize};

use crate::record::Record;
use crate::worked::Worked;
use crate::Error;

const NOTE: &str = "owes";
pub const KEPT: i64 = 30 * clock::DAY;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Debt {
    pub at: i64,
    pub keys: Vec<String>,
    pub from: i64,
}

#[derive(Debug, Clone)]
pub struct Owing {
    pub id: SessionId,
    pub debt: Debt,
    raw: String,
}

impl Debt {
    pub(crate) fn begin(tx: &Tx<'_>, id: &SessionId, at: i64) -> Result<(), Error> {
        let Some(session) = Record::get(tx, id)? else {
            return Ok(());
        };
        if session.state == "ended" {
            return Ok(());
        }
        let keys = Worked::tickets_of(tx, &session);
        if keys.is_empty() {
            return Ok(());
        }
        let note = serde_json::to_string(&Debt {
            at,
            keys,
            from: Worked::fallback(tx, &session),
        })
        .unwrap_or_default();
        keep::put_note(tx, NOTE, id.as_str(), &note).map_err(Error::from)
    }

    pub(crate) fn carry(tx: &Tx<'_>, id: &SessionId, new: &SessionId) -> Result<(), Error> {
        if id == new {
            return Ok(());
        }
        if let Some(note) = Keep::on(tx).note_get(NOTE, id.as_str())? {
            keep::put_note(tx, NOTE, new.as_str(), &note)?;
            keep::clear_note(tx, NOTE, id.as_str())?;
        }
        Ok(())
    }

    pub fn all(conn: &impl AsRx) -> Vec<Owing> {
        Keep::on(conn)
            .notes(NOTE)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|(name, raw)| {
                Some(Owing {
                    id: name.parse().ok()?,
                    debt: serde_json::from_str(&raw).ok()?,
                    raw,
                })
            })
            .collect()
    }

    pub fn of_key(conn: &impl AsRx, key: &str) -> Vec<Owing> {
        Self::all(conn)
            .into_iter()
            .filter(|owing| owing.debt.keys.iter().any(|one| one == key))
            .collect()
    }

    pub fn settle(conn: &mut Db, owing: &Owing) {
        let id = owing.id.as_str();
        let cleared = conn.write(|tx| -> Result<(), Error> {
            if Keep::on(tx).note_get(NOTE, id)?.as_deref() == Some(owing.raw.as_str()) {
                keep::clear_note(tx, NOTE, id)?;
            }
            Ok(())
        });
        if let Err(why) = cleared {
            log::action(&format!("{id}: its debt was not cleared: {why}"));
        }
    }
}

impl Owing {
    pub fn lapsed(&self, now: i64) -> bool {
        now - self.debt.at > KEPT
    }
}
