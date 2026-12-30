use prw_core::session::Kind;
use prw_store::store::{params, AsRx, Db};
use prw_types::{ConversationId, SessionId};

use super::{Record, COLUMNS, FRESH_RUN};
use crate::sessionkey::SessionKey;
use crate::Error;

const HOLDS: &str = "((?1 != '' AND pr = ?1) OR (?1 = '' AND pr = '' AND ?2 != '' AND key = ?2))";

enum Ended<'a> {
    OfCard,
    Own(&'a SessionId),
}

#[derive(Debug, PartialEq, Eq)]
pub enum Claim {
    Placed(SessionId),
    Resumed(SessionId),
    Has(SessionId),
}

impl Record {
    pub fn next_id(
        conn: &impl AsRx,
        base: &str,
        pr: &str,
        kind: Kind,
        resumes: bool,
    ) -> Result<String, Error> {
        let rx = conn.as_rx();
        if resumes {
            if let Some(before) = Self::resumable(&rx, pr, &SessionKey::default(), kind)? {
                return Ok(before.id.to_string());
            }
        }
        let mut id = base.to_string();
        for round in 2.. {
            let taken: bool = rx
                .query_opt("SELECT 1 FROM sessions WHERE id = ?1", [&id], |_| Ok(true))?
                .is_some();
            if !taken {
                break;
            }
            id = format!("{base}-{round}");
        }
        Ok(id)
    }

    pub fn claim(conn: &mut Db, wanted: &Record, resumes: bool) -> Result<Claim, Error> {
        Self::place(conn, wanted, resumes.then_some(Ended::OfCard).as_ref())
    }

    pub fn claim_chat(
        conn: &mut Db,
        wanted: &Record,
        own: Option<&SessionId>,
    ) -> Result<Claim, Error> {
        Self::place(conn, wanted, own.map(Ended::Own).as_ref())
    }

    pub fn holding(
        conn: &impl AsRx,
        pr: &str,
        key: &SessionKey,
        kind: Kind,
    ) -> Result<Vec<Record>, Error> {
        conn.as_rx()
            .query_map(
                &format!(
                    "SELECT {COLUMNS} FROM sessions WHERE state != 'ended' AND {HOLDS}
                     AND (kind != 'review' OR ?3 = 'review') AND ((kind = 'chat') = (?3 = 'chat')) AND ((kind = 'local') = (?3 = 'local')) AND ((kind = 'watch') = (?3 = 'watch'))
                     ORDER BY since, id"
                ),
                params![pr, key, kind],
                Self::read,
            )
            .map_err(Error::Db)
    }

    pub(crate) fn resumable(
        conn: &impl AsRx,
        pr: &str,
        key: &SessionKey,
        kind: Kind,
    ) -> Result<Option<Record>, Error> {
        let rows =
            format!("sessions WHERE state = 'ended' AND kind = ?3 AND {HOLDS} ORDER BY began DESC");
        for row in Self::rows_of(conn, &rows, &[&pr, key, &kind])? {
            match row {
                Ok(session) => return Ok(Some(session)),
                Err(unread) => unread.log_once(),
            }
        }
        Ok(None)
    }

    fn place(conn: &mut Db, wanted: &Record, resume: Option<&Ended<'_>>) -> Result<Claim, Error> {
        conn.write(|tx| {
            let holding = Self::holding(tx, &wanted.pr, &wanted.key, wanted.kind)?;
            if let Some(held) = holding
                .into_iter()
                .find(|one| wanted.continued_from.as_ref() != Some(&one.id))
            {
                return Ok(Claim::Has(held.id));
            }
            let before = match resume {
                None => None,
                Some(Ended::OfCard) => Self::resumable(tx, &wanted.pr, &wanted.key, wanted.kind)?
                    .filter(|prior| prior.cli == wanted.cli),
                Some(Ended::Own(id)) => tx.query_opt(
                    &format!(
                        "SELECT {COLUMNS} FROM sessions WHERE state = 'ended' AND kind = 'chat' AND id = ?1"
                    ),
                    [id],
                    Self::read,
                )?,
            };
            if let Some(prior) = before {
                let drop_conv = prior.cli.provider().info().conversation_binds_folder()
                    && !Self::same_folder(&prior.folder, &wanted.folder);
                let conversation = if drop_conv {
                    prior.cli.provider().new_session_id()?
                } else {
                    prior.conversation
                };
                tx.exec(
                    &format!(
                        "UPDATE sessions SET state = 'starting', host = id, began = ?2, {FRESH_RUN},
                             restarted = 0, folder = ?3, pass = ?4, claude = ?5 WHERE id = ?1"
                    ),
                    params![
                        &prior.id,
                        wanted.began,
                        wanted.folder,
                        wanted.pass,
                        conversation.as_ref().map_or("", ConversationId::as_str),
                    ],
                )?;
                return Ok(Claim::Resumed(prior.id));
            }
            let id = Self::free_id(tx, &wanted.id)?;
            tx.exec(
                "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state, folder, began, pass, cli, cli_why, cli_model, cli_effort, continued_from, restarted)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?1, ?6, ?7, 'starting', ?8, ?7, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
                params![
                    &id,
                    wanted.kind,
                    wanted.key,
                    wanted.pr,
                    wanted.job,
                    wanted
                        .conversation
                        .as_ref()
                        .map_or("", ConversationId::as_str),
                    wanted.since,
                    wanted.folder,
                    wanted.pass,
                    wanted.cli,
                    wanted.cli_why,
                    wanted.cli_model,
                    wanted.cli_effort,
                    wanted
                        .continued_from
                        .as_ref()
                        .map_or("", SessionId::as_str),
                    wanted.restarted
                ],
            )?;
            Ok(Claim::Placed(id))
        })
    }

    pub(super) fn is_kept(conn: &impl AsRx, id: &SessionId) -> Result<bool, Error> {
        conn.as_rx()
            .query_row(
                "SELECT EXISTS (SELECT 1 FROM sessions WHERE id = ?1)",
                [id],
                |row| row.get(0),
            )
            .map_err(Error::Db)
    }

    pub fn free_id(conn: &impl AsRx, wanted: &SessionId) -> Result<SessionId, Error> {
        let mut id = wanted.clone();
        for round in 2.. {
            if !Self::is_kept(conn, &id)? {
                break;
            }
            id = wanted.suffixed(round);
        }
        Ok(id)
    }
}
