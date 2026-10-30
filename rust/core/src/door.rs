//! The door every state is written through. One `BEGIN IMMEDIATE` transaction per move, in this order: read the key's
//! row; refuse a sender that read another version as stale; ask the table, which gives a row for the state, the event
//! and the sender, or none; with no row the key parks with one line on its row and in state-machine.log, and nothing
//! moves; else write the state, the version plus one, since, by and why, and add the move; log one line. The same event
//! twice changes nothing. A refusal is a line, never a panic and never a silent drop.
use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde::Serialize;

use crate::table::{Registry, TableDef, Who};
use crate::wire::{refused, usage, Failure};
use crate::{clock, log, store};

/// One move asked for.
pub struct Call<'a> {
    pub tbl: &'a str,
    pub key: &'a str,
    pub event: &'a str,
    pub by: &'a str,
    /// The version of the key the sender read; None: the sender does not say.
    pub version: Option<i64>,
    pub why: Option<&'a str>,
}

/// What a move that was not refused did.
#[derive(Debug, PartialEq, Eq)]
pub enum Moved {
    Moved {
        from: String,
        to: String,
        version: i64,
    },
    /// The event had already led to the state the key is in: nothing changed.
    Same { state: String, version: i64 },
}

#[derive(Serialize)]
pub struct KeyState {
    pub tbl: String,
    pub key: String,
    pub state: String,
    pub word: String,
    pub owner: String,
    pub version: i64,
    pub since: String,
    pub by: String,
    pub why: String,
    pub parked: bool,
}

#[derive(Serialize)]
pub struct MoveRow {
    pub id: i64,
    pub tbl: String,
    pub key: String,
    pub event: String,
    pub from: String,
    pub to: String,
    pub by: String,
    pub at: String,
    pub why: String,
    pub version: i64,
    pub refused: bool,
}

fn broken(why: rusqlite::Error) -> Failure {
    usage(format!("pr-watch.db: {why}"))
}

/// Move the key as `call` says, or refuse with one line.
pub fn move_key(
    conn: &mut Connection,
    reg: &Registry,
    call: &Call,
    now: i64,
) -> Result<Moved, Failure> {
    let table = reg.table(call.tbl).ok_or_else(|| {
        usage(format!(
            "no table {}: the tables are {}",
            call.tbl,
            reg.names().join(", ")
        ))
    })?;
    let who = Who::of(call.by).ok_or_else(|| usage("--by is you, app, check or session:<id>"))?;
    let tx = store::write(conn).map_err(broken)?;
    let kept: Option<(String, i64)> = tx
        .query_row(
            "SELECT state, version FROM states WHERE tbl = ?1 AND key = ?2",
            params![call.tbl, call.key],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(broken)?;
    let (state, version) = kept.unwrap_or_default();
    let current = (!state.is_empty()).then_some(state.as_str());
    let shown = |id: &str| {
        table
            .state(id)
            .map_or(id.to_string(), |s| s.word.to_string())
    };

    if let Some(read) = call.version.filter(|read| *read != version) {
        let line = format!(
            "{} is at version {version}, not {read}: read it again",
            call.key
        );
        refuse(&tx, call, &state, version, &line, now, false).map_err(broken)?;
        tx.commit().map_err(broken)?;
        return Err(refused(line));
    }
    if let Some(row) = table.row(current, call.event, who) {
        let why = call.why.unwrap_or(call.event);
        let next = version + 1;
        tx.execute(
            "INSERT INTO states (tbl, key, state, version, since, \"by\", why) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT (tbl, key) DO UPDATE SET state = excluded.state, version = excluded.version,
             since = excluded.since, \"by\" = excluded.\"by\", why = excluded.why, parked = 0",
            params![call.tbl, call.key, row.to, next, now, call.by, why],
        )
        .map_err(broken)?;
        add_move(&tx, call, &state, row.to, next, now, why, false).map_err(broken)?;
        tx.commit().map_err(broken)?;
        tracing::info!(
            target: log::STATE_MACHINE,
            "{} {}: {} → {} by {} v{next} ({why})",
            call.tbl,
            call.key,
            current.map_or("no state".into(), shown),
            shown(row.to),
            call.by
        );
        return Ok(Moved::Moved {
            from: state,
            to: row.to.to_string(),
            version: next,
        });
    }
    if current.is_some_and(|now_in| table.leads_to(now_in, call.event, who)) {
        return Ok(Moved::Same { state, version });
    }
    let line = format!(
        "{} is {}: {} by {} is not a next step from there",
        call.key,
        current.map_or("without a state".into(), shown),
        call.event,
        call.by
    );
    refuse(&tx, call, &state, version, &line, now, true).map_err(broken)?;
    tx.commit().map_err(broken)?;
    tracing::info!(target: log::STATE_MACHINE, "{} {}: refused, parked: {line}", call.tbl, call.key);
    Err(refused(line))
}

/// A refused move is kept as a move with `refused` set; when it is a missing row, the key is parked with the line.
fn refuse(
    tx: &Transaction,
    call: &Call,
    state: &str,
    version: i64,
    line: &str,
    now: i64,
    park: bool,
) -> rusqlite::Result<()> {
    if park {
        tx.execute(
            "INSERT INTO states (tbl, key, state, version, since, \"by\", why, parked) VALUES (?1, ?2, '', 0, ?3, ?4, ?5, 1)
             ON CONFLICT (tbl, key) DO UPDATE SET parked = 1, why = excluded.why",
            params![call.tbl, call.key, now, call.by, line],
        )?;
    }
    add_move(tx, call, state, "", version, now, line, true)
}

#[allow(clippy::too_many_arguments)]
fn add_move(
    tx: &Transaction,
    call: &Call,
    from: &str,
    to: &str,
    version: i64,
    now: i64,
    why: &str,
    refused: bool,
) -> rusqlite::Result<()> {
    tx.execute(
        "INSERT INTO moves (tbl, key, event, frm, \"to\", \"by\", at, why, version, refused)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![call.tbl, call.key, call.event, from, to, call.by, now, why, version, refused],
    )
    .map(|_| ())
}

/// The kept states, one table's or all, sorted by table and key.
pub fn list(
    conn: &Connection,
    reg: &Registry,
    tbl: Option<&str>,
) -> Result<Vec<KeyState>, Failure> {
    if let Some(name) = tbl.filter(|name| reg.table(name).is_none()) {
        return Err(usage(format!(
            "no table {name}: the tables are {}",
            reg.names().join(", ")
        )));
    }
    let mut query = conn
        .prepare(
            "SELECT tbl, key, state, version, since, \"by\", why, parked FROM states
             WHERE ?1 IS NULL OR tbl = ?1 ORDER BY tbl, key",
        )
        .map_err(broken)?;
    let rows = query
        .query_map([tbl], |row| {
            let (tbl, state): (String, String) = (row.get(0)?, row.get(2)?);
            let known = reg.table(&tbl).and_then(|table| table.state(&state));
            Ok(KeyState {
                word: known.map_or(state.clone(), |s| s.word.to_string()),
                owner: known.map_or("nobody".into(), |s| s.owner.word()),
                tbl,
                key: row.get(1)?,
                state,
                version: row.get(3)?,
                since: clock::stamp(row.get(4)?),
                by: row.get(5)?,
                why: row.get(6)?,
                parked: row.get::<_, i64>(7)? != 0,
            })
        })
        .map_err(broken)?;
    rows.collect::<Result<_, _>>().map_err(broken)
}

/// The moves made at or after `since` (seconds), oldest first.
pub fn moves(conn: &Connection, since: i64) -> Result<Vec<MoveRow>, Failure> {
    let mut query = conn
        .prepare(
            "SELECT id, tbl, key, event, frm, \"to\", \"by\", at, why, version, refused FROM moves
             WHERE at >= ?1 ORDER BY id",
        )
        .map_err(broken)?;
    let rows = query
        .query_map([since], |row| {
            Ok(MoveRow {
                id: row.get(0)?,
                tbl: row.get(1)?,
                key: row.get(2)?,
                event: row.get(3)?,
                from: row.get(4)?,
                to: row.get(5)?,
                by: row.get(6)?,
                at: clock::stamp(row.get(7)?),
                why: row.get(8)?,
                version: row.get(9)?,
                refused: row.get::<_, i64>(10)? != 0,
            })
        })
        .map_err(broken)?;
    rows.collect::<Result<_, _>>().map_err(broken)
}

/// Delete everything kept for one key: its state, its moves and its picture. Ok(false): it had nothing.
pub fn forget(conn: &mut Connection, tbl: &str, key: &str) -> Result<bool, Failure> {
    let tx = store::write(conn).map_err(broken)?;
    let gone = delete_key(&tx, tbl, key).map_err(broken)?;
    tx.commit().map_err(broken)?;
    if gone {
        tracing::info!(target: log::STATE_MACHINE, "{tbl} {key}: forgotten");
    }
    Ok(gone)
}

fn delete_key(tx: &Transaction, tbl: &str, key: &str) -> rusqlite::Result<bool> {
    let args = params![tbl, key];
    tx.execute("DELETE FROM moves WHERE tbl = ?1 AND key = ?2", args)?;
    tx.execute("DELETE FROM pictures WHERE tbl = ?1 AND key = ?2", args)?;
    Ok(tx.execute("DELETE FROM states WHERE tbl = ?1 AND key = ?2", args)? > 0)
}

/// The daily step: a key's rows go `keep_days` after its end state. Returns how many keys went.
pub fn prune(
    conn: &mut Connection,
    reg: &Registry,
    now: i64,
    keep_days: u32,
) -> Result<usize, Failure> {
    let cutoff = now - i64::from(keep_days) * clock::DAY;
    let tx = store::write(conn).map_err(broken)?;
    let mut gone = Vec::new();
    for table in reg.tables() {
        gone.extend(ended_before(&tx, table, cutoff).map_err(broken)?);
    }
    for (tbl, key) in &gone {
        delete_key(&tx, tbl, key).map_err(broken)?;
    }
    tx.commit().map_err(broken)?;
    for (tbl, key) in &gone {
        tracing::info!(target: log::STATE_MACHINE, "{tbl} {key}: forgotten, {keep_days} days after its end");
    }
    Ok(gone.len())
}

fn ended_before(
    tx: &Transaction,
    table: &TableDef,
    cutoff: i64,
) -> rusqlite::Result<Vec<(String, String)>> {
    let mut found = Vec::new();
    let mut query =
        tx.prepare("SELECT key FROM states WHERE tbl = ?1 AND state = ?2 AND since < ?3")?;
    for state in table.states.iter().filter(|state| state.end) {
        for key in query.query_map(params![table.name, state.id, cutoff], |row| {
            row.get::<_, String>(0)
        })? {
            found.push((table.name.to_string(), key?));
        }
    }
    Ok(found)
}
