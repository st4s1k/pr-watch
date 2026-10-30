//! One record per session in pr-watch.db: who owns it. A job claims its place here before its host starts, in one
//! write: the PR's session if it has one, else a place under the cap, else it waits. Nothing else keeps who owns a
//! session, and a message finds its session by the PR here, never by a name.
use std::path::Path;

use prw_core::clock;
use prw_core::session::client;
use prw_core::store::{self, Connection};
use rusqlite::{params, OptionalExtension, Row};

/// A session is Starting from its claim until its host answers; this long before a silent host counts as gone.
const START_GRACE: i64 = 30;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    pub id: String,
    pub kind: String,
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
}

/// What a claim got.
#[derive(Debug, PartialEq, Eq)]
pub enum Claim {
    /// The record is made, under this id.
    Placed(String),
    /// This live session already holds the PR (or the ticket, when the job has no PR).
    Has(String),
    /// `live` sessions run and the cap is `cap`: the job waits its turn.
    Waits { live: usize, cap: usize },
}

const COLUMNS: &str = "id, kind, key, pr, job, host, claude, since, state";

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
    })
}

fn broken(why: rusqlite::Error) -> String {
    format!("pr-watch.db: {why}")
}

/// Claims a place for `wanted` (its `id` is the name to try; a taken name gets a round: `-2`, `-3`).
pub fn claim(conn: &mut Connection, wanted: &Record, cap: usize) -> Result<Claim, String> {
    let tx = store::write(conn).map_err(broken)?;
    let held = tx
        .query_row(
            "SELECT id FROM sessions WHERE state != 'ended' AND (
                 (?1 != '' AND pr = ?1) OR (?1 = '' AND pr = '' AND ?2 != '' AND key = ?2))",
            params![wanted.pr, wanted.key],
            |row| row.get::<_, String>(0),
        )
        .optional()
        .map_err(broken)?;
    if let Some(id) = held {
        return Ok(Claim::Has(id));
    }
    let live: i64 = tx
        .query_row(
            "SELECT count(*) FROM sessions WHERE state != 'ended'",
            [],
            |row| row.get(0),
        )
        .map_err(broken)?;
    let live = usize::try_from(live).unwrap_or_default();
    if live >= cap {
        return Ok(Claim::Waits { live, cap });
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
        &format!(
            "INSERT INTO sessions ({COLUMNS}) VALUES (?1, ?2, ?3, ?4, ?5, ?1, ?6, ?7, 'starting')"
        ),
        params![
            id,
            wanted.kind,
            wanted.key,
            wanted.pr,
            wanted.job,
            wanted.claude,
            wanted.since
        ],
    )
    .map_err(broken)?;
    tx.commit().map_err(broken)?;
    Ok(Claim::Placed(id))
}

/// Moves the record to `state` (a state of the session table).
pub fn set_state(conn: &mut Connection, id: &str, state: &str) -> Result<(), String> {
    let tx = store::write(conn).map_err(broken)?;
    tx.execute(
        "UPDATE sessions SET state = ?2 WHERE id = ?1",
        params![id, state],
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

/// Ends the records whose host is gone: a place under the cap is given back when its host ends.
pub fn reap(conn: &mut Connection, state_dir: &Path) -> Result<(), String> {
    let now = clock::now();
    for record in live(conn)? {
        let starting = record.state == "starting" && record.since + START_GRACE > now;
        if !starting && client::info(state_dir, &record.host).is_err() {
            set_state(conn, &record.id, "ended")?;
        }
    }
    Ok(())
}
