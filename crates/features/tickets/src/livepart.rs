use prw_core::log;
use prw_core::session::Kind;
use prw_sessions::end::End;
use prw_sessions::lane::Lane;
use prw_sessions::record::Record;
use prw_store::store::Db;

use crate::parts::{unit, Parts};
use crate::rules::parts::Kept;
use crate::unread::Unread;
use crate::Error;

pub(crate) struct LivePart {
    pub(crate) ticket: String,
    pub(crate) repo: String,
    pub(crate) session: Record,
}

impl LivePart {
    pub(crate) fn works_there_now(repo: &str) -> String {
        format!("the ticket's session works in {repo} now")
    }

    fn of(session: Record) -> Option<Self> {
        if session.kind != Kind::Build {
            return None;
        }
        Some(Self {
            ticket: session.key.ticket()?.to_string(),
            repo: session.key.part_repo()?.to_string(),
            session,
        })
    }

    pub(crate) fn all(conn: &Db) -> Result<Vec<Self>, Unread> {
        Ok(Record::live(conn)
            .map_err(Unread::Sessions)?
            .into_iter()
            .filter_map(Self::of)
            .collect())
    }

    fn of_ticket_in(conn: &Db, ticket: &str, repo: &str) -> Result<Vec<Self>, Error> {
        let unit = unit(ticket, repo);
        Ok(Record::live_that(
            conn,
            |one| one.key.to_string() == unit,
            |unread| unread.may_work_on(&unit),
        )?
        .into_iter()
        .filter_map(Self::of)
        .collect())
    }

    pub(crate) fn end_in(
        &self,
        lane: &impl Lane,
        end: &End<'_>,
        why: &str,
    ) -> Result<Option<String>, Error> {
        let unit = self.session.key.to_string();
        let before = lane
            .read(|conn| Parts::kept(conn, &unit))?
            .map_err(|unread| Error::Stored(unread.why()))?
            .unwrap_or_default();
        if !end.close_in(lane, &self.session)? {
            return Ok(None);
        }
        let ended = why.to_string();
        lane.write(move |conn| {
            let now = Kept { ended, ..before };
            Parts::keep_it(conn, &unit, &now);
        })?;
        let line = format!("{}: its part in {} ended: {why}", self.ticket, self.repo);
        log::action(&line);
        Ok(Some(line))
    }

    pub(crate) fn end_for_its_ticket(
        lane: &impl Lane,
        end: &End<'_>,
        ticket: &str,
        repo: &str,
    ) -> Result<(), Error> {
        for part in lane.read(|conn| Self::of_ticket_in(conn, ticket, repo))?? {
            part.end_in(lane, end, &Self::works_there_now(repo))?;
        }
        Ok(())
    }
}
