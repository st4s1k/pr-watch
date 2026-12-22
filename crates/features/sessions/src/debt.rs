use prw_core::log;
use prw_store::keep::{self, Keep, OWED_TIME};
use prw_store::store::{AsRx, Db, Tx};
use prw_types::{clock, ConversationId, SessionId};
use serde::{Deserialize, Serialize};

use crate::record::Record;
use crate::worked::Worked;
use crate::Error;

pub const KEPT: i64 = 30 * clock::DAY;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Debt {
    pub at: i64,
    pub keys: Vec<String>,
    pub from: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation: Option<ConversationId>,
}

#[derive(Debug, Clone)]
pub struct Owing {
    pub id: SessionId,
    pub debt: Debt,
    note_name: String,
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
        Self::put(tx, &session, id.as_str(), session.conversation.clone(), at)
    }

    pub(crate) fn for_conversation(
        tx: &Tx<'_>,
        session: &Record,
        conversation: &ConversationId,
        at: i64,
    ) -> Result<(), Error> {
        let name = format!("{}:{conversation}", session.id);
        Self::put(tx, session, &name, Some(conversation.clone()), at)
    }

    fn put(
        tx: &Tx<'_>,
        session: &Record,
        name: &str,
        conversation: Option<ConversationId>,
        at: i64,
    ) -> Result<(), Error> {
        let keys = Worked::tickets_of(tx, session);
        if keys.is_empty() {
            return Ok(());
        }
        let note = serde_json::to_string(&Debt {
            at,
            keys,
            from: Worked::fallback(tx, session),
            conversation,
        })
        .unwrap_or_default();
        keep::put_note(tx, OWED_TIME, name, &note).map_err(Error::from)
    }

    pub(crate) fn carry(tx: &Tx<'_>, id: &SessionId, new: &SessionId) -> Result<(), Error> {
        if id == new {
            return Ok(());
        }
        if let Some(note) = Keep::on(tx).note_get(OWED_TIME, id.as_str())? {
            keep::put_note(tx, OWED_TIME, new.as_str(), &note)?;
            keep::clear_note(tx, OWED_TIME, id.as_str())?;
        }
        Worked::carry_under(tx, OWED_TIME, id, new)
    }

    pub fn all(conn: &impl AsRx) -> Vec<Owing> {
        let mut out: Vec<Owing> = Keep::on(conn)
            .notes(OWED_TIME)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|(name, raw)| {
                let id = name.split_once(':').map_or(name.as_str(), |(id, _)| id);
                Some(Owing {
                    id: id.parse().ok()?,
                    debt: serde_json::from_str(&raw).ok()?,
                    note_name: name,
                    raw,
                })
            })
            .collect();
        out.sort_by(|a, b| {
            a.debt
                .at
                .cmp(&b.debt.at)
                .then_with(|| a.note_name.cmp(&b.note_name))
        });
        out
    }

    pub fn of_key(conn: &impl AsRx, key: &str) -> Vec<Owing> {
        Self::all(conn)
            .into_iter()
            .filter(|owing| owing.debt.keys.iter().any(|one| one == key))
            .collect()
    }

    pub fn settle(conn: &mut Db, owing: &Owing) {
        let name = owing.note_name.as_str();
        let cleared = conn.write(|tx| -> Result<(), Error> {
            if Keep::on(tx).note_get(OWED_TIME, name)?.as_deref() == Some(owing.raw.as_str()) {
                keep::clear_note(tx, OWED_TIME, name)?;
            }
            Ok(())
        });
        if let Err(why) = cleared {
            log::action(&format!("{}: its debt was not cleared: {why}", owing.id));
        }
    }
}

impl Owing {
    pub fn lapsed(&self, now: i64) -> bool {
        now - self.debt.at > KEPT
    }
}
