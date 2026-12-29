use prw_store::claimed;
use prw_store::keep;
use prw_store::store::Db;
use prw_types::statedir::StateDir;
use prw_types::{StateVersion, TicketKey};
use serde_json::Value;

use crate::claims::{Claims, Yours};
use crate::localwork::LocalWork;
use crate::parts::Parts;
use crate::prs::TicketPrs;
use crate::read;
use crate::rules::ticketrun::{
    RestartAction, RestartFacts, RowGate, RowOwner, StartPlan, TicketPrState,
};
use crate::steps::Steps;
use crate::ticket::Ticket;
use crate::Error;

#[derive(Clone)]
pub(crate) struct TicketRestart {
    own: Option<claimed::Note>,
    clear_step: bool,
}

pub(crate) enum RestartCheck {
    None,
    ReleaseOwn,
    Fresh(TicketRestart),
}

impl TicketRestart {
    pub(crate) fn check(
        conn: &Db,
        ticket: &Ticket,
        prs: &TicketPrs,
        row: Option<&Value>,
        owner: RowOwner,
        you: bool,
    ) -> Result<RestartCheck, Error> {
        let key = ticket.key();
        let own = you
            .then(|| Claims::own_note(conn, key))
            .transpose()?
            .flatten();
        let word = ticket.step_word();
        let prs = match Yours::of(prs, key) {
            Yours::Nothing => TicketPrState::Nothing,
            Yours::Open(_) => TicketPrState::Open,
            Yours::Ended => TicketPrState::Ended,
        };
        let action = RestartFacts {
            you,
            jira_done: row.is_some_and(read::done),
            own_task: own.is_some(),
            step_word: word.as_deref(),
            prs,
        }
        .decide();
        match action {
            RestartAction::None => Ok(RestartCheck::None),
            RestartAction::ReleaseOwn => {
                match StartPlan::row_gate(key, owner, false, false, None) {
                    RowGate::Ok => {}
                    RowGate::NotAmongYours => return Err(Error::NotAmongYours(key.to_string())),
                    RowGate::Refused(line) => return Err(Error::Refused(line)),
                }
                if !ticket.sessions(conn)?.is_empty() {
                    return Err(Error::Refused(format!("{key}: a session works on it")));
                }
                Ok(RestartCheck::ReleaseOwn)
            }
            RestartAction::RestartFresh => {
                if !ticket.sessions(conn)?.is_empty() {
                    return Err(Error::Refused(format!("{key}: a session works on it")));
                }
                Ok(RestartCheck::Fresh(Self {
                    own,
                    clear_step: word.is_some(),
                }))
            }
        }
    }

    pub(crate) fn keeps_claim_check(&self) -> bool {
        self.own.is_none()
    }

    pub(crate) fn clear_before_start(
        restart: Option<&Self>,
        state_dir: &StateDir,
        conn: &mut Db,
        key: &str,
        pinned: Option<i64>,
        version: Option<StateVersion>,
    ) -> Result<Option<i64>, Error> {
        match restart {
            Some(reset) => {
                reset.clear(state_dir, conn, key, version)?;
                Ok(None)
            }
            None => Ok(pinned),
        }
    }

    pub(crate) fn clear(
        &self,
        state_dir: &StateDir,
        conn: &mut Db,
        key: &str,
        version: Option<StateVersion>,
    ) -> Result<(), Error> {
        Ticket::of(conn, key).pinned(version)?;
        if let Some(expected) = &self.own {
            let ticket: TicketKey = key.parse().map_err(|_| Error::NoJiraKey(key.to_string()))?;
            if claimed::Claims(conn).note(&ticket)?.as_ref() != Some(expected) {
                return Err(Error::Stale);
            }
            keep::Keep::on(conn).note_del(claimed::NOTE, key)?;
        }
        Self::clear_stale(state_dir, conn, key, self.clear_step)
    }

    pub(crate) fn clear_stale(
        state_dir: &StateDir,
        conn: &mut Db,
        key: &str,
        clear_step: bool,
    ) -> Result<(), Error> {
        LocalWork::clear(state_dir, conn, key);
        Parts::clear(conn, key)?;
        Steps::undone(conn, key)?;
        if clear_step {
            Ticket::of(conn, key).forget(conn)?;
        }
        Ok(())
    }
}
