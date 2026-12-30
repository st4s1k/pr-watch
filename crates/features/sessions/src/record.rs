use std::path::Path;

use prw_core::cli::Cli;
use prw_core::config::Settings;
#[cfg(test)]
use prw_core::log;
use prw_core::session::Kind;
use prw_store::pass::Pass;
#[cfg(test)]
use prw_store::store::{params, Db};
use prw_store::store::{AsRx, Row, SqlError, SqlResult, SqlType};
#[cfg(test)]
use prw_types::loads::{Load, Loads};
use prw_types::prkey::PrKey;
use prw_types::{ConversationId, SessionId};

use crate::hosted::Hosted;
use crate::options;
use crate::sessionkey::SessionKey;
use crate::unreadrow::UnreadRow;
use crate::wait::Wait;
use crate::{Error, Session};

mod claim;
mod conversation;
mod query;
mod write;

pub use claim::Claim;
pub use query::AllButLost;
pub use write::{Change, Restarted};

pub(super) const COLUMNS: &str = "id, kind, key, pr, job, host, claude, since, state, folder, began, event, event_at, now, tool, tool_at, restarted, doing, waits, waits_on, line_at, first_prompt, pass, cli, cli_why, cli_model, cli_effort, continued_from, ended_why";

pub(super) const FRESH_RUN: &str = "event = '', event_at = 0, now = '', tool = '', tool_at = 0, doing = '', waits = '', waits_on = '', line_at = 0, ended_why = ''";

pub const GO_ON: &str = "Go on where you stopped.";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    pub id: SessionId,
    pub kind: Kind,
    pub key: SessionKey,
    pub pr: String,
    pub job: String,
    pub host: Option<SessionId>,
    pub conversation: Option<ConversationId>,
    pub since: i64,
    pub state: String,
    pub folder: String,
    pub began: i64,
    pub event: String,
    pub event_at: i64,
    pub now: String,
    pub tool: String,
    pub tool_at: i64,
    pub restarted: bool,
    pub line: Line,
    pub first: String,
    pub pass: options::Pass,
    pub cli: Cli,
    pub cli_why: String,
    pub cli_model: String,
    pub cli_effort: String,
    pub continued_from: Option<SessionId>,
    pub ended_why: String,
}

impl Record {
    pub fn new(id: SessionId) -> Record {
        Record {
            id,
            kind: Kind::default(),
            key: SessionKey::default(),
            pr: String::new(),
            job: String::new(),
            host: None,
            conversation: None,
            since: 0,
            state: String::new(),
            folder: String::new(),
            began: 0,
            event: String::new(),
            event_at: 0,
            now: String::new(),
            tool: String::new(),
            tool_at: 0,
            restarted: false,
            line: Line::default(),
            first: String::new(),
            pass: options::Pass::default(),
            cli: Cli::default(),
            cli_why: String::new(),
            cli_model: String::new(),
            cli_effort: String::new(),
            continued_from: None,
            ended_why: String::new(),
        }
    }

    pub fn works_in(&self, folder: &Path) -> bool {
        Path::new(&self.folder).starts_with(folder)
    }

    pub fn hosted(&self) -> Hosted {
        Hosted {
            id: self.id.clone(),
            host: self.host.clone(),
        }
    }

    pub fn first_or<'a>(&'a self, otherwise: &'a str) -> &'a str {
        if self.first.is_empty() {
            otherwise
        } else {
            &self.first
        }
    }

    pub fn opening(&self) -> Option<&'static str> {
        self.cli.provider().info().opening
    }

    pub fn waits_for_task(&self) -> bool {
        self.opening().is_some() && !self.first.is_empty()
    }

    pub(crate) fn waiting_task(&self) -> &str {
        if self.waits_for_task() {
            &self.first
        } else {
            ""
        }
    }

    pub(crate) fn unheard(&self) -> bool {
        self.opening().is_some() && self.first.is_empty() && self.event_at == 0
    }

    pub fn waits(&self) -> Option<Wait> {
        if self.state == "waits_for_approval" {
            Some(Wait::Approval)
        } else {
            self.waits_for_task().then_some(Wait::Start)
        }
    }

    pub fn go_on_words(&self) -> &str {
        self.first_or(GO_ON)
    }

    pub fn repo(&self) -> &str {
        if let Some(repo) = PrKey::repo_of(&self.pr) {
            return repo;
        }
        match &self.key {
            SessionKey::Part(_, repo) => repo.as_str(),
            SessionKey::Ticket(ticket) => {
                Self::repo_of_ticket_folder(&self.folder, ticket.as_str())
            }
            SessionKey::Pr(_) | SessionKey::Chat(_) | SessionKey::Empty => "",
        }
    }

    pub fn hears(&self) -> bool {
        !matches!(self.kind, Kind::Conflict | Kind::Check)
    }

    pub fn beat(&self) -> i64 {
        [self.event_at, self.tool_at, self.line.at, self.began]
            .into_iter()
            .max()
            .unwrap_or_default()
    }

    pub fn last_sign(&self) -> i64 {
        self.event_at.max(self.began)
    }

    pub(crate) fn lasted(
        &self,
        conn: &impl AsRx,
        attached: bool,
        settings: &Settings,
        now: i64,
    ) -> bool {
        let since = self.last_sign();
        if self.kind != Kind::Review {
            return Session::overdue(&self.state, since, now, settings);
        }
        self.state == "idle"
            && !attached
            && now > since + settings.stay_open_minutes() * 60
            && !matches!(Pass::kept(conn, &self.pr), Ok(Some(Pass::Paused)))
    }

    pub fn is_still(&self, conn: &impl AsRx) -> bool {
        Record::get(conn, &self.id)
            .ok()
            .flatten()
            .is_some_and(|kept| kept.state == self.state && kept.began == self.began)
    }

    pub fn is_solving(&self) -> bool {
        self.kind == Kind::Conflict && self.state != "ended" && !self.pr.is_empty()
    }

    fn repo_of_ticket_folder<'a>(folder: &'a str, key: &str) -> &'a str {
        Path::new(folder)
            .file_name()
            .and_then(|name| name.to_str())
            .and_then(|name| name.strip_suffix(key)?.strip_suffix('-'))
            .unwrap_or("")
    }

    fn session_in(row: &Row, col: usize) -> SqlResult<Option<SessionId>> {
        let raw: String = row.get(col)?;
        (!raw.is_empty())
            .then(|| raw.parse())
            .transpose()
            .map_err(|err| SqlError::FromSqlConversionFailure(col, SqlType::Text, Box::new(err)))
    }

    pub(crate) fn host_in(row: &Row) -> SqlResult<Option<SessionId>> {
        Self::session_in(row, 5)
    }

    pub(super) fn read(row: &Row) -> SqlResult<Record> {
        let raw_conversation: String = row.get(6)?;
        let conversation = (!raw_conversation.is_empty())
            .then(|| raw_conversation.parse())
            .transpose()
            .map_err(|err| SqlError::FromSqlConversionFailure(6, SqlType::Text, Box::new(err)))?;
        Ok(Record {
            id: row.get(0)?,
            kind: row.get(1)?,
            key: row.get(2)?,
            pr: row.get(3)?,
            job: row.get(4)?,
            host: Self::host_in(row)?,
            conversation,
            since: row.get(7)?,
            state: row.get(8)?,
            folder: row.get(9)?,
            began: row.get(10)?,
            event: row.get(11)?,
            event_at: row.get(12)?,
            now: row.get(13)?,
            tool: row.get(14)?,
            tool_at: row.get(15)?,
            restarted: row.get::<_, i64>(16)? != 0,
            line: Line {
                doing: row.get(17)?,
                waits: row.get(18)?,
                on: row.get(19)?,
                at: row.get(20)?,
            },
            first: row.get(21)?,
            pass: row.get(22)?,
            cli: row.get(23)?,
            cli_why: row.get(24)?,
            cli_model: row.get(25)?,
            cli_effort: row.get(26)?,
            continued_from: Self::session_in(row, 27)?,
            ended_why: row.get(28)?,
        })
    }

    pub(super) fn rows_of(
        conn: &impl AsRx,
        rows: &str,
        of: &[&dyn rusqlite::ToSql],
    ) -> Result<Vec<Result<Record, UnreadRow>>, Error> {
        conn.as_rx()
            .query_map(&format!("SELECT {COLUMNS} FROM {rows}"), of, |row| {
                Ok(Self::read(row).map_err(|why| UnreadRow::of(row, why)))
            })
            .map_err(Error::Db)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Line {
    pub doing: String,
    pub waits: String,
    pub on: String,
    pub at: i64,
}

impl Line {
    pub fn for_a_person(&self) -> bool {
        let words: Vec<String> = self
            .on
            .to_lowercase()
            .split(|c: char| !c.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .map(String::from)
            .collect();
        let on = format!(" {} ", words.join(" "));
        let pr_watch = [" pr watch ", " prw ", " the app ", " github "]
            .iter()
            .any(|name| on.contains(name));
        !self.waits.is_empty() && !pr_watch
    }
}

#[cfg(test)]
#[path = "tests/record.rs"]
mod tests;
