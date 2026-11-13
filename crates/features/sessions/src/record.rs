//! One record per session in pr-watch.db: who owns it. A job claims its place here before its host starts, in one
//! write: the PR's session if it has one, else a new place. Nothing else keeps who owns a
//! session, and a message finds its session by the PR here, never by a name.
use prw_core::config::Settings;
use std::path::Path;

use prw_core::git::{said, Git};
use prw_core::log;
use prw_core::pass::Pass;
use prw_core::prkey::PrKey;
use prw_core::session::Kind;
use prw_core::statedir::StateDir;
use prw_core::store::{self, Connection};
use rusqlite::{params, OptionalExtension, Row};

use crate::launch::resume_with;
use crate::Session;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Record {
    pub id: String,
    pub kind: Kind,
    /// The ticket's own key; a subtask's too. Empty when the job has none.
    pub key: String,
    /// `<repo>#<number>`; empty when the job has no PR yet.
    pub pr: String,
    pub job: String,
    pub host: String,
    /// Claude Code's own session id, for `claude --resume`.
    pub claude: String,
    pub since: i64,
    pub state: String,
    /// The folder it works in; empty: a folder of its own under the state folder.
    pub folder: String,
    /// When its current host began: `since` for the first, the resume's time for a later one.
    pub began: i64,
    /// The latest event of its hooks (`stop`, `approval`, `idle`, `end`, `tool`) and when it came.
    pub event: String,
    pub event_at: i64,
    /// What it says it is doing (the Stop hook) and its newest tool call's description with its time.
    pub now: String,
    pub tool: String,
    pub tool_at: i64,
    /// True after a SessionEnd with no done started it again; a stop clears it.
    pub restarted: bool,
    /// The line it keeps about itself (`prw now`): what it does, what it waits for and on whom, and when it said so.
    pub line: Line,
}

impl Record {
    /// The session's repo: its PR's, else the one a part's key names (`<KEY>@<repo>`), else the one its ticket folder
    /// is made for (`.../tickets/<repo>-<KEY>`). Empty when none says.
    pub fn repo(&self) -> &str {
        if let Some(repo) = PrKey::repo_of(&self.pr) {
            return repo;
        }
        match self.key.split_once('@') {
            Some((_, repo)) => repo,
            None => repo_of_ticket_folder(&self.folder, &self.key),
        }
    }

    /// True for a session that hears its PR's findings, comments and failing checks. A conflict session and a
    /// failing-check session have one job each and hear none of them.
    pub fn hears(&self) -> bool {
        !matches!(self.kind, Kind::Conflict | Kind::Check)
    }

    /// True when the session has lasted past its time at `now`. A review session stays open `stay_open_minutes` after
    /// its pass instead of the Idle table's time, and not while its terminal is open (`attached`) or its pass is
    /// paused: that one waits for Resume, however long.
    pub(crate) fn lasted(
        &self,
        conn: &Connection,
        attached: bool,
        state_dir: &StateDir,
        now: i64,
    ) -> bool {
        let since = self.event_at.max(self.began);
        if self.kind != Kind::Review {
            return crate::overdue(&self.state, since, now);
        }
        self.state == "idle"
            && !attached
            && now > since + Settings::of(state_dir).stay_open_minutes() * 60
            && !matches!(Pass::kept(conn, &self.pr), Ok(Some(Pass::Paused)))
    }

    /// This ended session goes on with `text`. Origin is fetched in its folder first, so a session taken up days
    /// later reads today's main: its own `git fetch` is refused. The session still goes on when the fetch fails.
    pub fn go_on(&self, state_dir: &StateDir, text: &str) -> Result<(), String> {
        if !self.folder.is_empty() {
            let fetched = Git::find().and_then(|git| {
                git.run(Path::new(&self.folder), &["fetch", "--quiet", "origin"])
                    .map_err(said)
            });
            if let Err(why) = fetched {
                log::action(&format!(
                    "{}: origin not fetched before it goes on: {why}",
                    self.id
                ));
            }
        }
        resume_with(state_dir, &self.id, text)
    }
}

/// The repo a ticket's checkout (`checkouts/tickets/<repo>-<KEY>`) is of; empty for any other folder.
fn repo_of_ticket_folder<'a>(folder: &'a str, key: &str) -> &'a str {
    std::path::Path::new(folder)
        .file_name()
        .and_then(|name| name.to_str())
        .and_then(|name| name.strip_suffix(key)?.strip_suffix('-'))
        .unwrap_or("")
}

/// What a session says about itself: `waits` and `on` come together or not at all.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Line {
    pub doing: String,
    pub waits: String,
    pub on: String,
    pub at: i64,
}

/// What a claim got.
#[derive(Debug, PartialEq, Eq)]
pub enum Claim {
    /// The record is made, under this id.
    Placed(String),
    /// An ended session of this PR (or ticket) and kind is taken up again, under its id: `claude --resume`. Only when the
    /// claim says `resumes` (the kind's table does).
    Resumed(String),
    /// This live session already holds the PR (or the ticket, when the job has no PR).
    Has(String),
}

const COLUMNS: &str = "id, kind, key, pr, job, host, claude, since, state, folder, began, event, event_at, now, tool, tool_at, restarted, doing, waits, waits_on, line_at";

/// The sessions that hold what `?1` (the PR) and `?2` (the ticket) name: the PR's, else a ticket's with no PR.
const HOLDS: &str = "((?1 != '' AND pr = ?1) OR (?1 = '' AND pr = '' AND ?2 != '' AND key = ?2))";

fn read(row: &Row) -> rusqlite::Result<Record> {
    Ok(Record {
        id: row.get(0)?,
        kind: row.get(1)?,
        key: row.get(2)?,
        pr: row.get(3)?,
        job: row.get(4)?,
        host: row.get(5)?,
        claude: row.get(6)?,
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
    })
}

fn broken(why: rusqlite::Error) -> String {
    format!("pr-watch.db: {why}")
}

/// Claims a place for `wanted` (its `id` is the name to try; a taken name gets a round: `-2`, `-3`). With `resumes`
/// the PR's ended session of the kind is taken up again; without, the job gets a new session.
pub fn claim(conn: &mut Connection, wanted: &Record, resumes: bool) -> Result<Claim, String> {
    let tx = store::write(conn).map_err(broken)?;
    let held = tx
        .query_row(
            &format!(
                "SELECT id FROM sessions WHERE state != 'ended' AND {HOLDS}
                 AND (kind != 'review' OR ?3 = 'review')"
            ),
            params![wanted.pr, wanted.key, wanted.kind],
            |row| row.get::<_, String>(0),
        )
        .optional()
        .map_err(broken)?;
    if let Some(id) = held {
        return Ok(Claim::Has(id));
    }
    let before = if !resumes {
        None
    } else {
        tx.query_row(
            &format!(
                "SELECT id FROM sessions WHERE state = 'ended' AND kind = ?3 AND {HOLDS}
                 ORDER BY began DESC LIMIT 1"
            ),
            params![wanted.pr, wanted.key, wanted.kind],
            |row| row.get::<_, String>(0),
        )
        .optional()
        .map_err(broken)?
    };
    if let Some(id) = before {
        tx.execute(
            "UPDATE sessions SET state = 'starting', host = id, began = ?2, event = '', event_at = 0, now = '',
                 tool = '', tool_at = 0, restarted = 0, folder = ?3 WHERE id = ?1",
            params![id, wanted.began, wanted.folder],
        )
        .map_err(broken)?;
        tx.commit().map_err(broken)?;
        return Ok(Claim::Resumed(id));
    }
    let mut id = wanted.id.clone();
    for round in 2.. {
        let taken: bool = tx
            .query_row("SELECT 1 FROM sessions WHERE id = ?1", [&id], |_| Ok(true))
            .optional()
            .map_err(broken)?
            .is_some();
        if !taken {
            break;
        }
        id = format!("{}-{round}", wanted.id);
    }
    tx.execute(
        "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state, folder, began)
         VALUES (?1, ?2, ?3, ?4, ?5, ?1, ?6, ?7, 'starting', ?8, ?7)",
        params![
            id,
            wanted.kind,
            wanted.key,
            wanted.pr,
            wanted.job,
            wanted.claude,
            wanted.since,
            wanted.folder
        ],
    )
    .map_err(broken)?;
    tx.commit().map_err(broken)?;
    Ok(Claim::Placed(id))
}

/// Moves the record to `state`.
pub fn set_state(conn: &mut Connection, id: &str, state: Session) -> Result<(), String> {
    let tx = store::write(conn).map_err(broken)?;
    tx.execute(
        "UPDATE sessions SET state = ?2 WHERE id = ?1",
        params![id, state.id()],
    )
    .map_err(broken)?;
    tx.commit().map_err(broken)
}

/// The sessions that have not ended, oldest first.
pub fn live(conn: &Connection) -> Result<Vec<Record>, String> {
    let mut query = conn
        .prepare(&format!(
            "SELECT {COLUMNS} FROM sessions WHERE state != 'ended' ORDER BY since, id"
        ))
        .map_err(broken)?;
    let rows = query.query_map([], read).map_err(broken)?;
    rows.collect::<Result<_, _>>().map_err(broken)
}

/// The live session that holds `pr`.
pub fn of_pr(conn: &Connection, pr: &str) -> Result<Option<Record>, String> {
    conn.query_row(
        &format!("SELECT {COLUMNS} FROM sessions WHERE state != 'ended' AND pr = ?1"),
        [pr],
        read,
    )
    .optional()
    .map_err(broken)
}

/// The plan or build session PR Watch started for the ticket, and whether it still lives: the newest one, live or ended.
pub fn of_ticket(conn: &Connection, ticket: &str) -> Result<Option<Record>, String> {
    conn.query_row(
        &format!(
            "SELECT {COLUMNS} FROM sessions WHERE key = ?1 AND kind IN ('plan', 'build') ORDER BY began DESC LIMIT 1"
        ),
        [ticket],
        read,
    )
    .optional()
    .map_err(broken)
}

/// The story's session: the live plan or build session of the ticket, none for a ticket with no key or none running.
pub fn story_of(conn: &Connection, ticket: &str) -> Result<Option<Record>, String> {
    if ticket.is_empty() {
        return Ok(None);
    }
    Ok(live(conn)?
        .into_iter()
        .find(|session| session.kind.on_ticket() && session.key == ticket))
}

/// The live session that works on `pr`: the live session that holds it, a review session apart (it only reads).
pub fn worker_of_pr(conn: &Connection, pr: &str) -> Result<Option<Record>, String> {
    conn.query_row(
        &format!(
            "SELECT {COLUMNS} FROM sessions WHERE state != 'ended' AND pr = ?1 AND kind != 'review'"
        ),
        [pr],
        read,
    )
    .optional()
    .map_err(broken)
}

/// The session `id`.
pub fn get(conn: &Connection, id: &str) -> Result<Option<Record>, String> {
    conn.query_row(
        &format!("SELECT {COLUMNS} FROM sessions WHERE id = ?1"),
        [id],
        read,
    )
    .optional()
    .map_err(broken)
}

/// Every session prw has started, live or ended, newest first.
pub fn all(conn: &Connection) -> Result<Vec<Record>, String> {
    let mut query = conn
        .prepare(&format!(
            "SELECT {COLUMNS} FROM sessions ORDER BY began DESC, id"
        ))
        .map_err(broken)?;
    let rows = query.query_map([], read).map_err(broken)?;
    rows.collect::<Result<_, _>>().map_err(broken)
}

/// What an event of a hook changes. A `None` leaves the field as it is.
#[derive(Default)]
pub struct Change<'a> {
    pub state: Option<Session>,
    pub event: &'a str,
    pub now: Option<&'a str>,
    pub tool: Option<&'a str>,
    pub restarted: Option<bool>,
}

/// Keeps `change` on the session `id`, as of `at`.
pub fn change(conn: &mut Connection, id: &str, change: &Change, at: i64) -> Result<(), String> {
    let tx = store::write(conn).map_err(broken)?;
    tx.execute(
        "UPDATE sessions SET state = COALESCE(?2, state), event = ?3, event_at = ?4, now = COALESCE(?5, now),
             tool = COALESCE(?6, tool), tool_at = IIF(?6 IS NULL, tool_at, ?4),
             restarted = COALESCE(?7, restarted) WHERE id = ?1",
        params![
            id,
            change.state.map(Session::id),
            change.event,
            at,
            change.now,
            change.tool,
            change.restarted
        ],
    )
    .map_err(broken)?;
    tx.commit().map_err(broken)
}

/// True when the session's owner reported its done in this run of it (a done before its last resume is not this run's).
pub fn done_since(conn: &Connection, record: &Record) -> Result<bool, String> {
    conn.query_row(
        "SELECT 1 FROM dones WHERE job = ?1 AND at >= ?2",
        params![record.id, record.began],
        |_| Ok(()),
    )
    .optional()
    .map(|found| found.is_some())
    .map_err(broken)
}

/// The record's kind (and job) and folder changed, for a session that goes on as another kind or in another folder:
/// the ticket's repo moved. `restarted` is cleared so its end starts it again.
pub fn retarget(conn: &mut Connection, id: &str, kind: Kind, folder: &str) -> Result<(), String> {
    let tx = store::write(conn).map_err(broken)?;
    tx.execute(
        "UPDATE sessions SET kind = ?2, job = ?2, folder = ?3, restarted = 0 WHERE id = ?1",
        params![id, kind, folder],
    )
    .map_err(broken)?;
    tx.commit().map_err(broken)
}

/// The record's kind (and job) changed and nothing else: a short pass runs as a review session and is named for its own job.
pub fn relabel(conn: &mut Connection, id: &str, kind: Kind) -> Result<(), String> {
    let tx = store::write(conn).map_err(broken)?;
    tx.execute(
        "UPDATE sessions SET kind = ?2, job = ?2 WHERE id = ?1",
        params![id, kind],
    )
    .map_err(broken)?;
    tx.commit().map_err(broken)
}

/// Whether the session's one start again is spent: set when it is started again, cleared when it is resumed on your word.
pub fn set_restarted(conn: &mut Connection, id: &str, spent: bool) -> Result<(), String> {
    let tx = store::write(conn).map_err(broken)?;
    tx.execute(
        "UPDATE sessions SET restarted = ?2 WHERE id = ?1",
        params![id, spent],
    )
    .map_err(broken)?;
    tx.commit().map_err(broken)
}

/// A session taken up again: a new host begins now.
pub fn restart(conn: &mut Connection, id: &str, began: i64) -> Result<(), String> {
    let tx = store::write(conn).map_err(broken)?;
    tx.execute(
        "UPDATE sessions SET state = 'starting', began = ?2 WHERE id = ?1",
        params![id, began],
    )
    .map_err(broken)?;
    tx.commit().map_err(broken)
}

/// The live session that holds `word`: a ticket's key, or a PR as `<repo>#<number>`.
pub fn of_word(conn: &Connection, word: &str) -> Result<Option<Record>, String> {
    conn.query_row(
        &format!(
            "SELECT {COLUMNS} FROM sessions WHERE state != 'ended' AND (pr = ?1 OR key = ?1)
             ORDER BY since DESC LIMIT 1"
        ),
        [word],
        read,
    )
    .optional()
    .map_err(broken)
}

/// Keeps `line` as the session's own line (an empty one clears it).
pub fn set_line(conn: &mut Connection, id: &str, line: &Line) -> Result<(), String> {
    let tx = store::write(conn).map_err(broken)?;
    tx.execute(
        "UPDATE sessions SET doing = ?2, waits = ?3, waits_on = ?4, line_at = ?5 WHERE id = ?1",
        params![id, line.doing, line.waits, line.on, line.at],
    )
    .map_err(broken)?;
    tx.commit().map_err(broken)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(pr: &str, key: &str, folder: &str) -> Record {
        Record {
            pr: pr.into(),
            key: key.into(),
            folder: folder.into(),
            ..Record::default()
        }
    }

    #[test]
    fn a_session_knows_its_repo_from_its_pr() {
        assert_eq!(record("orders#5", "", "").repo(), "orders");
    }

    #[test]
    fn a_session_knows_its_repo_from_its_part_key() {
        assert_eq!(record("", "ABC-7@orders", "").repo(), "orders");
    }

    #[test]
    fn a_session_knows_its_repo_from_its_ticket_folder() {
        let folder = "/s/checkouts/tickets/orders-ABC-7";
        assert_eq!(record("", "ABC-7", folder).repo(), "orders");
        assert_eq!(record("", "ABC-7", "/s/other").repo(), "");
        assert_eq!(record("", "ABC-7", "").repo(), "");
    }
}
