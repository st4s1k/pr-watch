use crate::Error;
use prw_core::config::Settings;
use std::path::Path;

use prw_core::cli::Cli;
use prw_core::git::{said, Git};
use prw_core::log;
use prw_core::programs::Programs;
use prw_core::session::Kind;
use prw_core::sessions::Sessions;
use prw_core::GitError;
use prw_store::pass::Pass;
use prw_store::store::{params, AsRx, Db, Row, Rx, SqlError, SqlResult, SqlType};
use prw_types::hostpath::HostPath;
use prw_types::loads::{Load, Loads};
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use prw_types::{clock, ConversationId, SessionId, TicketKey};
use std::collections::{HashMap, HashSet};

use crate::debt::Debt;
use crate::hosted::Hosted;
use crate::lastonticket::LastOnTicket;
use crate::launch::Launcher;
use crate::options;
use crate::sessionkey::SessionKey;
use crate::unreadrow::UnreadRow;
use crate::wait::Wait;
use crate::worked::Worked;
use crate::Session;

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

pub const GO_ON: &str = "Go on where you stopped.";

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

    pub fn has_conversation(&self, folder: &Path) -> bool {
        let Some(id) = self.conversation.as_ref() else {
            return false;
        };
        if self.cli.provider().info().conversation_binds_folder() {
            if self.folder.is_empty()
                || folder.as_os_str().is_empty()
                || !HostPath::same(Path::new(&self.folder), folder)
                || !Path::new(&self.folder).is_dir()
            {
                return false;
            }
            return self.cli.folder_log(folder, id).is_some();
        }
        self.cli.conversation_log(folder, id).is_some()
    }

    fn same_folder(left: &str, right: &str) -> bool {
        match (left.is_empty(), right.is_empty()) {
            (true, true) => true,
            (false, false) => HostPath::same(Path::new(left), Path::new(right)),
            _ => false,
        }
    }

    pub fn conversation_origin_folder(
        conn: &impl AsRx,
        id: &ConversationId,
    ) -> Result<Option<String>, Error> {
        conn.as_rx()
            .query_opt(
                "SELECT folder FROM sessions WHERE claude = ?1 AND folder != '' ORDER BY since ASC, began ASC, rowid ASC LIMIT 1",
                [id],
                |row| row.get(0),
            )
            .map_err(Error::Db)
    }

    pub(crate) fn reusable_from<'a>(
        conn: &impl AsRx,
        conv: &'a ConversationId,
        target: Option<&Path>,
        cli: Cli,
    ) -> Result<Option<&'a ConversationId>, Error> {
        let existing = Self::of_conversation(conn, conv)?;
        if existing.as_ref().is_some_and(|one| one.cli != cli) {
            return Ok(None);
        }
        if !cli.provider().info().conversation_binds_folder() {
            return Ok(Some(conv));
        }
        let Some(target) = target.filter(|dir| !dir.as_os_str().is_empty()) else {
            return Ok(None);
        };
        let Some(prior) = existing.filter(|one| !one.folder.is_empty()) else {
            return Ok(None);
        };
        if !HostPath::same(Path::new(&prior.folder), target) || !target.is_dir() {
            return Ok(None);
        }
        if let Some(origin) = Self::conversation_origin_folder(conn, conv)? {
            if !HostPath::same(Path::new(&origin), target) {
                return Ok(None);
            }
        }
        Ok(cli.folder_log(target, conv).map(|_| conv))
    }

    pub(crate) fn resumable_in(&self, conn: &impl AsRx, folder: &Path) -> Result<bool, Error> {
        if !self.has_conversation(folder) {
            return Ok(false);
        }
        if !self.cli.provider().info().conversation_binds_folder() {
            return Ok(true);
        }
        let Some(conv) = self.conversation.as_ref() else {
            return Ok(false);
        };
        match Self::conversation_origin_folder(conn, conv)? {
            Some(origin) => {
                let origin = Path::new(&origin);
                Ok(HostPath::same(origin, folder) && origin.is_dir())
            }
            None => Ok(true),
        }
    }

    pub(crate) fn prepare_resume(
        &mut self,
        conn: &mut Db,
        folder: &Path,
        requested: bool,
    ) -> Result<bool, Error> {
        let resume = requested && self.resumable_in(conn, folder)?;
        if !resume
            && self.cli.provider().info().conversation_binds_folder()
            && self.conversation.is_some()
        {
            let fresh = self.cli.provider().new_session_id()?;
            Self::replace_conversation(conn, &self.id, fresh.as_ref())?;
            self.conversation = fresh;
        }
        Ok(resume)
    }

    pub fn of_conversation(conn: &impl AsRx, id: &ConversationId) -> Result<Option<Record>, Error> {
        conn.as_rx()
            .query_opt(
                &format!(
                    "SELECT {COLUMNS} FROM sessions WHERE claude = ?1 ORDER BY began DESC LIMIT 1"
                ),
                [id],
                Self::read,
            )
            .map_err(Error::Db)
    }

    pub fn go_on(
        &self,
        state_dir: &StateDir,
        sessions: &dyn Sessions,
        programs: &dyn Programs,
        git: Result<&dyn Git, &GitError>,
        text: &str,
    ) -> Result<SessionId, Error> {
        if !self.folder.is_empty() {
            let fetched = git.map_err(ToString::to_string).and_then(|git| {
                git.fetch(Path::new(&self.folder), &[])
                    .map_err(|failed| GitError::Git(said(failed)).to_string())
            });
            if let Err(why) = fetched {
                log::action(&format!(
                    "{}: origin not fetched before it goes on: {why}",
                    self.id
                ));
            }
        }
        Launcher::resume_only(state_dir, sessions, programs, &self.id, text)
    }

    fn repo_of_ticket_folder<'a>(folder: &'a str, key: &str) -> &'a str {
        std::path::Path::new(folder)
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

    fn read(row: &Row) -> SqlResult<Record> {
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

    pub fn set_state(conn: &mut Db, id: &SessionId, state: Session) -> Result<(), Error> {
        conn.write(|tx| {
            if state == Session::Ended {
                Debt::begin(tx, id, clock::now())?;
            }
            tx.exec(
                "UPDATE sessions SET state = ?2 WHERE id = ?1",
                params![id, state.id()],
            )?;
            Ok(())
        })
    }

    pub fn end_as(conn: &mut Db, id: &SessionId, why: &str) -> Result<(), Error> {
        conn.write(|tx| {
            Debt::begin(tx, id, clock::now())?;
            tx.exec(
                "UPDATE sessions SET state = 'ended', ended_why = ?2 WHERE id = ?1",
                params![id, why],
            )?;
            Ok(())
        })
    }

    pub fn remove(conn: &mut Db, id: &SessionId) -> Result<(), Error> {
        conn.write(|tx| {
            tx.exec("DELETE FROM sessions WHERE id = ?1", [id])?;
            Ok(())
        })
    }

    pub fn set_conversation(
        conn: &mut Db,
        id: &SessionId,
        conversation: &ConversationId,
    ) -> Result<(), Error> {
        Self::replace_conversation(conn, id, Some(conversation))
    }

    pub fn replace_conversation(
        conn: &mut Db,
        id: &SessionId,
        conversation: Option<&ConversationId>,
    ) -> Result<(), Error> {
        let claude = conversation.map_or("", ConversationId::as_str);
        conn.write(|tx| {
            tx.exec(
                "UPDATE sessions SET claude = ?2 WHERE id = ?1",
                params![id, claude],
            )?;
            Ok(())
        })
    }

    pub fn live(conn: &impl AsRx) -> Result<Vec<Record>, Error> {
        Self::among_live(conn, |rows| {
            rows.iter()
                .map(|row| row.as_ref().ok().cloned())
                .collect::<Option<Vec<Record>>>()
        })?
        .map_or_else(
            || {
                Self::live_rows(conn)?
                    .into_iter()
                    .collect::<Result<_, _>>()
                    .map_err(|unread| unread.why)
            },
            Ok,
        )
    }

    fn among_live<T>(
        conn: &impl AsRx,
        pick: impl Fn(&[Result<Record, UnreadRow>]) -> T,
    ) -> Result<T, Error> {
        let rx = conn.as_rx();
        Self::shelved_live(&rx, &pick)
            .unwrap_or_else(|| Self::live_rows(&rx).map(|rows| pick(&rows)))
    }

    pub fn live_that(
        conn: &impl AsRx,
        takes: impl Fn(&Record) -> bool,
        may_take: impl Fn(&UnreadRow) -> bool,
    ) -> Result<Vec<Record>, Error> {
        Self::among_live(conn, |rows| Self::taken(rows, &takes, &may_take))?
    }

    pub fn all_that(
        conn: &impl AsRx,
        takes: impl Fn(&Record) -> bool,
        may_take: impl Fn(&UnreadRow) -> bool,
    ) -> Result<Vec<Record>, Error> {
        Self::taken(&Self::all_rows(conn)?, takes, may_take)
    }

    fn taken(
        rows: &[Result<Record, UnreadRow>],
        takes: impl Fn(&Record) -> bool,
        may_take: impl Fn(&UnreadRow) -> bool,
    ) -> Result<Vec<Record>, Error> {
        let mut taken = Vec::new();
        for row in rows {
            match row {
                Ok(one) if takes(one) => taken.push(one.clone()),
                Ok(_) => {}
                Err(unread) if may_take(unread) => {
                    return Err(Error::Unread(unread.to_string()));
                }
                Err(unread) => unread.log_once(),
            }
        }
        Ok(taken)
    }

    fn shelved_live<T>(
        rx: &Rx<'_>,
        pick: impl Fn(&[Result<Record, UnreadRow>]) -> T,
    ) -> Option<Result<T, Error>> {
        rx.shelved(
            "sessions:live",
            || Self::live_rows(rx),
            |rows: &Vec<Result<Record, UnreadRow>>| pick(rows),
        )
    }

    pub fn live_rows(conn: &impl AsRx) -> Result<Vec<Result<Record, UnreadRow>>, Error> {
        Loads::note(Load::Live);
        Self::rows_of(conn, LIVE, &[])
    }

    pub fn all_rows(conn: &impl AsRx) -> Result<Vec<Result<Record, UnreadRow>>, Error> {
        Loads::note(Load::Sessions);
        Self::rows_of(conn, ALL, &[])
    }

    fn rows_of(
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

    pub fn of_pr(conn: &impl AsRx, pr: &str) -> Result<Option<Record>, Error> {
        conn.as_rx()
            .query_opt(
                &format!("SELECT {COLUMNS} FROM sessions WHERE state != 'ended' AND pr = ?1 AND kind != 'chat'"),
                [pr],
                Self::read,
            )
            .map_err(Error::Db)
    }

    pub fn of_ticket(conn: &impl AsRx, ticket: &TicketKey) -> Result<Option<Record>, Error> {
        Self::of_key(conn, &SessionKey::Ticket(ticket.clone()))
    }

    pub fn of_key(conn: &impl AsRx, key: &SessionKey) -> Result<Option<Record>, Error> {
        conn.as_rx()
            .query_opt(
                &format!(
                    "SELECT {COLUMNS} FROM sessions WHERE key = ?1 AND kind IN ('plan', 'build') ORDER BY began DESC LIMIT 1"
                ),
                [key],
                Self::read,
            )
            .map_err(Error::Db)
    }

    pub fn last_of_pr(conn: &impl AsRx, pr: &str, kind: Kind) -> Result<Option<Record>, Error> {
        conn.as_rx()
            .query_opt(
                &format!(
                    "SELECT {COLUMNS} FROM sessions WHERE pr = ?1 AND kind = ?2 ORDER BY began DESC LIMIT 1"
                ),
                params![pr, kind],
                Self::read,
            )
            .map_err(Error::Db)
    }

    pub fn story_of(conn: &impl AsRx, ticket: &TicketKey) -> Result<Option<Record>, Error> {
        Ok(Self::live(conn)?.into_iter().find(|session| {
            session.kind.on_ticket()
                && session.key.ticket() == Some(ticket)
                && session.key.part_repo().is_none()
        }))
    }

    pub fn worker_of_pr(conn: &impl AsRx, pr: &str) -> Result<Option<Record>, Error> {
        let rx = conn.as_rx();
        if let Some(Ok(Some(worker))) = Self::shelved_live(&rx, |rows| {
            rows.iter().all(Result::is_ok).then(|| {
                rows.iter()
                    .flatten()
                    .find(|one| one.pr == pr && !matches!(one.kind, Kind::Review | Kind::Chat))
                    .cloned()
            })
        }) {
            return Ok(worker);
        }
        rx.query_opt(
            &format!(
                "SELECT {COLUMNS} FROM sessions WHERE state != 'ended' AND pr = ?1 AND kind NOT IN ('review', 'chat')
                 ORDER BY since, id LIMIT 1"
            ),
            [pr],
            Self::read,
        )
        .map_err(Error::Db)
    }

    pub fn get_live(
        conn: &impl AsRx,
        id: &SessionId,
    ) -> Result<Option<Result<Record, UnreadRow>>, Error> {
        Self::live_row(conn, id.as_str())
    }

    pub(crate) fn live_row(
        conn: &impl AsRx,
        id: &str,
    ) -> Result<Option<Result<Record, UnreadRow>>, Error> {
        let rows = "sessions WHERE id = ?1 AND state != 'ended'";
        Ok(Self::rows_of(conn, rows, &[&id])?.pop())
    }

    pub fn get(conn: &impl AsRx, id: &SessionId) -> Result<Option<Record>, Error> {
        conn.as_rx()
            .query_opt(
                &format!("SELECT {COLUMNS} FROM sessions WHERE id = ?1"),
                [id],
                Self::read,
            )
            .map_err(Error::Db)
    }

    pub fn all(conn: &impl AsRx) -> Result<Vec<Record>, Error> {
        Loads::note(Load::Sessions);
        conn.as_rx()
            .query_map(&format!("SELECT {COLUMNS} FROM {ALL}"), [], Self::read)
            .map_err(Error::Db)
    }

    pub fn all_but_lost(conn: &impl AsRx) -> Result<AllButLost, Error> {
        let rows = Self::all_rows(conn)?;
        let read = Self::taken(&rows, |_| true, |row| !row.ended)?;
        let lost = rows.into_iter().filter_map(Result::err).collect();
        Ok(AllButLost { read, lost })
    }

    pub fn last_on_ticket(conn: &impl AsRx, key: &str) -> Result<LastOnTicket, Error> {
        Self::last_on_ticket_since(conn, key, None)
    }

    pub fn last_on_ticket_since(
        conn: &impl AsRx,
        key: &str,
        since: Option<i64>,
    ) -> Result<LastOnTicket, Error> {
        let rx = conn.as_rx();
        if let Some(Ok(last)) = rx.shelved(
            "sessions:on_ticket",
            || Self::on_tickets(&rx),
            |on_tickets: &HashMap<String, Vec<Result<Record, UnreadRow>>>| {
                let rows = on_tickets.get(key).map_or(&[][..], Vec::as_slice);
                LastOnTicket::among(rows, since)
            },
        ) {
            return last;
        }
        let rows = format!("sessions WHERE key = ?1 AND {}", Self::newest_on_ticket());
        LastOnTicket::among(&Self::rows_of(&rx, &rows, &[&key])?, since)
    }

    fn newest_on_ticket() -> String {
        let elsewhere: Vec<String> = Kind::ALL
            .into_iter()
            .filter(|kind| !kind.on_ticket())
            .map(|kind| format!("'{}'", kind.word()))
            .collect();
        format!(
            "kind NOT IN ({}) ORDER BY kind = '{}' DESC, began DESC, id DESC",
            elsewhere.join(", "),
            Kind::Build.word()
        )
    }

    fn on_tickets(rx: &Rx<'_>) -> Result<HashMap<String, Vec<Result<Record, UnreadRow>>>, Error> {
        let rows = format!("sessions WHERE {}", Self::newest_on_ticket());
        let mut on_tickets: HashMap<String, Vec<Result<Record, UnreadRow>>> = HashMap::new();
        for row in Self::rows_of(rx, &rows, &[])? {
            let key = match &row {
                Ok(session) => Some(&session.key),
                Err(unread) => unread.key.as_ref(),
            };
            if let Some(key) = key.map(ToString::to_string) {
                on_tickets.entry(key).or_default().push(row);
            }
        }
        Ok(on_tickets)
    }

    pub fn last_build_on_ticket_since(
        conn: &impl AsRx,
        key: &str,
        since: Option<i64>,
    ) -> Result<Option<Record>, Error> {
        conn.as_rx()
            .query_opt(
                &format!(
                    "SELECT {COLUMNS} FROM sessions WHERE key = ?1 AND kind = ?2 AND began >= ?3
                     ORDER BY began DESC, id DESC LIMIT 1"
                ),
                params![key, Kind::Build, since.unwrap_or(i64::MIN)],
                Self::read,
            )
            .map_err(Error::Db)
    }

    pub fn has_ticket_session(conn: &impl AsRx, key: &str) -> Result<bool, Error> {
        let rx = conn.as_rx();
        let kinds = params![Kind::Plan, Kind::Build, Kind::Mine];
        rx.shelved(
            "sessions:ticket_keys",
            || {
                rx.query_map(
                    "SELECT DISTINCT key FROM sessions WHERE kind IN (?1, ?2, ?3)",
                    kinds,
                    |row| row.get::<_, String>(0),
                )
                .map(|keys| keys.into_iter().collect())
                .map_err(Error::Db)
            },
            |keys: &HashSet<String>| keys.contains(key),
        )
        .unwrap_or_else(|| {
            rx.query_row(
                "SELECT EXISTS (SELECT 1 FROM sessions WHERE key = ?1 AND kind IN (?2, ?3, ?4))",
                params![key, Kind::Plan, Kind::Build, Kind::Mine],
                |row| row.get(0),
            )
            .map_err(Error::Db)
        })
    }

    pub fn solving(conn: &impl AsRx) -> Result<Vec<Record>, Error> {
        conn.as_rx()
            .query_map(
                &format!(
                    "SELECT {COLUMNS} FROM sessions WHERE kind = ?1 AND state != 'ended' AND pr != ''
                     ORDER BY began DESC, id"
                ),
                params![Kind::Conflict],
                Self::read,
            )
            .map_err(Error::Db)
    }

    pub fn is_solving(&self) -> bool {
        self.kind == Kind::Conflict && self.state != "ended" && !self.pr.is_empty()
    }

    pub fn change(conn: &mut Db, id: &SessionId, change: &Change, at: i64) -> Result<(), Error> {
        conn.write(|tx| {
            if change.state == Some(Session::Ended) {
                Debt::begin(tx, id, at)?;
            }
            tx.exec(
                "UPDATE sessions SET state = COALESCE(?2, state), event = ?3, event_at = ?4, now = COALESCE(?5, now),
                     tool = COALESCE(?6, tool), tool_at = IIF(?6 IS NULL, tool_at, ?4),
                     restarted = COALESCE(?7, restarted), first_prompt = IIF(?8, '', first_prompt) WHERE id = ?1 AND state != 'ended'",
                params![
                    id,
                    change.state.map(Session::id),
                    change.event,
                    at,
                    change.now,
                    change.tool,
                    change.restarted,
                    change.heard
                ],
            )?;
            Ok(())
        })
    }

    pub fn done_since(&self, conn: &impl AsRx) -> Result<bool, Error> {
        Self::job_done_since(conn, self.id.as_str(), self.began)
    }

    pub(crate) fn job_done_since(conn: &impl AsRx, id: &str, began: i64) -> Result<bool, Error> {
        let rx = conn.as_rx();
        rx.shelved(
            "dones:last",
            || {
                rx.query_map("SELECT job, MAX(at) FROM dones GROUP BY job", [], |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
                })
                .map(|rows| rows.into_iter().collect())
                .map_err(Error::Db)
            },
            |last: &HashMap<String, i64>| last.get(id).is_some_and(|at| *at >= began),
        )
        .unwrap_or_else(|| {
            rx.query_opt(
                "SELECT 1 FROM dones WHERE job = ?1 AND at >= ?2",
                params![id, began],
                |_| Ok(()),
            )
            .map(|found| found.is_some())
            .map_err(Error::Db)
        })
    }

    pub fn retarget(
        conn: &mut Db,
        id: &SessionId,
        kind: Kind,
        folder: &str,
        conversation: Option<&ConversationId>,
    ) -> Result<(), Error> {
        let claude = conversation.map_or("", ConversationId::as_str);
        conn.write(|tx| {
            tx.exec(
                "UPDATE sessions SET kind = ?2, job = ?2, folder = ?3, claude = ?4, restarted = 0 WHERE id = ?1",
                params![id, kind, folder, claude],
            )?;
            Ok(())
        })
    }

    fn is_kept(conn: &impl AsRx, id: &SessionId) -> Result<bool, Error> {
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

    pub fn rename(conn: &mut Db, id: &SessionId, new: &SessionId) -> Result<(), Error> {
        conn.write(|tx| {
            if id != new && Self::is_kept(tx, new)? {
                return Err(Error::Stored(format!(
                    "a session named {new} is kept already"
                )));
            }
            let (old_by, new_by) = (format!("session:{id}"), format!("session:{new}"));
            tx.exec(
                "UPDATE sessions SET id = ?2 WHERE id = ?1",
                params![id, new],
            )?;
            for table in ["states", "moves"] {
                tx.exec(
                    &format!("UPDATE {table} SET \"by\" = ?2 WHERE \"by\" = ?1"),
                    params![old_by, new_by],
                )?;
            }
            for table in ["chats", "chat_asks"] {
                tx.exec(
                    &format!("UPDATE {table} SET session = ?2 WHERE session = ?1"),
                    params![id, new],
                )?;
            }
            Debt::carry(tx, id, new)?;
            Worked::carry_marks(tx, id, new)?;
            Ok(())
        })
    }

    pub fn relabel(conn: &mut Db, id: &SessionId, kind: Kind) -> Result<(), Error> {
        conn.write(|tx| {
            tx.exec(
                "UPDATE sessions SET kind = ?2, job = ?2 WHERE id = ?1",
                params![id, kind],
            )?;
            Ok(())
        })
    }

    pub fn set_restarted(conn: &mut Db, id: &SessionId, spent: bool) -> Result<(), Error> {
        conn.write(|tx| {
            tx.exec(
                "UPDATE sessions SET restarted = ?2 WHERE id = ?1",
                params![id, spent],
            )?;
            Ok(())
        })
    }

    pub fn set_first(conn: &mut Db, id: &SessionId, text: &str) -> Result<(), Error> {
        conn.write(|tx| {
            tx.exec(
                "UPDATE sessions SET first_prompt = ?2, event = '', event_at = 0 WHERE id = ?1",
                params![id, text],
            )?;
            Ok(())
        })
    }

    pub(crate) fn take_first(conn: &mut Db, id: &SessionId, text: &str) -> Result<bool, Error> {
        conn.write(|tx| {
            let kept = tx.exec(
                "UPDATE sessions SET first_prompt = ?2 WHERE id = ?1 AND first_prompt = '' AND event_at = 0",
                params![id, text],
            )?;
            Ok(kept == 1)
        })
    }

    pub fn restart(conn: &mut Db, id: &SessionId, began: i64) -> Result<Restarted, Error> {
        conn.write(|tx| {
            let rows = tx.exec(
                &format!(
                    "UPDATE sessions SET state = 'starting', host = id, began = ?2, {FRESH_RUN}
                     WHERE id = ?1 AND state = 'ended'"
                ),
                params![id, began],
            )?;
            Ok(if rows > 0 {
                Restarted::Claimed
            } else {
                Restarted::RunsAlready
            })
        })
    }

    pub fn of_word(conn: &impl AsRx, word: &str) -> Result<Option<Record>, Error> {
        conn.as_rx()
            .query_opt(
                &format!(
                    "SELECT {COLUMNS} FROM sessions WHERE state != 'ended' AND kind != 'chat' AND (pr = ?1 OR key = ?1)
                     ORDER BY since DESC LIMIT 1"
                ),
                [word],
                Self::read,
            )
            .map_err(Error::Db)
    }

    pub fn set_line(conn: &mut Db, id: &SessionId, line: &Line) -> Result<(), Error> {
        conn.write(|tx| {
            tx.exec(
                "UPDATE sessions SET doing = ?2, waits = ?3, waits_on = ?4, line_at = ?5 WHERE id = ?1",
                params![id, line.doing, line.waits, line.on, line.at],
            )?;
            Ok(())
        })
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

pub struct AllButLost {
    pub read: Vec<Record>,
    pub lost: Vec<UnreadRow>,
}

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub enum Restarted {
    Claimed,
    RunsAlready,
}

const COLUMNS: &str = "id, kind, key, pr, job, host, claude, since, state, folder, began, event, event_at, now, tool, tool_at, restarted, doing, waits, waits_on, line_at, first_prompt, pass, cli, cli_why, cli_model, cli_effort, continued_from, ended_why";

const ALL: &str = "sessions ORDER BY began DESC, id";

const LIVE: &str = "sessions WHERE state != 'ended' ORDER BY since, id";

const FRESH_RUN: &str = "event = '', event_at = 0, now = '', tool = '', tool_at = 0, doing = '', waits = '', waits_on = '', line_at = 0, ended_why = ''";

const HOLDS: &str = "((?1 != '' AND pr = ?1) OR (?1 = '' AND pr = '' AND ?2 != '' AND key = ?2))";

#[derive(Default)]
pub struct Change<'a> {
    pub state: Option<Session>,
    pub event: &'a str,
    pub now: Option<&'a str>,
    pub tool: Option<&'a str>,
    pub restarted: Option<bool>,
    pub heard: bool,
}

#[cfg(test)]
#[path = "tests/record.rs"]
mod tests;
