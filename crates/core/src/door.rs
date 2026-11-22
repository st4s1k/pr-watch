//! The door every state is written through. One `BEGIN IMMEDIATE` transaction per move, in this order: read the key's
//! row; refuse a sender that read another version as stale; ask the table, which gives a row for the state, the event
//! and the sender, or none; with no row the key parks with one line on its row and in state-machine.log, and nothing
//! moves; a rule of the state it leads to that the key fails parks it the same, with the rule named; else write the state, the version plus one, since, by and why, and add the move; log one line. The same event
//! twice changes nothing. A refusal is a line, never a panic and never a silent drop.
use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde::Serialize;

use crate::store::{broken, Store};
use crate::table::{Registry, TableDef, Who};
use crate::wire::{refused, usage, Failure};
use crate::{clock, log};

pub use crate::doormachine::{Advance, Machine};

/// One move asked for.
pub struct Call<'a> {
    pub tbl: &'a str,
    pub key: &'a str,
    pub event: &'a str,
    pub by: &'a str,
    /// The version of the key the sender read; None: the sender does not say.
    pub version: Option<i64>,
    pub why: Option<&'a str>,
    /// The kind of job the state it leads to runs: the row keeps its id, `<kind>-<key>-<version>`.
    pub job_kind: Option<&'a str>,
}

/// What a move that was not refused did.
#[derive(Debug, PartialEq, Eq)]
pub enum Moved {
    Moved {
        from: String,
        to: String,
        version: i64,
        /// The id of the job that owns the new state; empty when it runs none.
        job: String,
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
    /// The job that owns the state now.
    pub job: String,
    /// What waits for its turn, one line each (a done from a job that does not own the state).
    pub waiting: String,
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

impl Call<'_> {
    /// The only way in: move the key as the call says, or refuse with one line.
    pub fn send(&self, conn: &mut Connection, reg: &Registry, now: i64) -> Result<Moved, Failure> {
        let table = reg.table(self.tbl).ok_or_else(|| {
            usage(format!(
                "no table {}: the tables are {}",
                self.tbl,
                reg.names().join(", ")
            ))
        })?;
        let who =
            Who::of(self.by).ok_or_else(|| usage("--by is you, app, check or session:<id>"))?;
        let tx = Store::write(conn).map_err(broken)?;
        let kept: Option<(String, i64)> = tx
            .query_row(
                "SELECT state, version FROM states WHERE tbl = ?1 AND key = ?2",
                params![self.tbl, self.key],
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

        if let Some(read) = self.version.filter(|read| *read != version) {
            let line = format!(
                "{} is at version {version}, not {read}: read it again",
                self.key
            );
            refuse(&tx, self, &state, version, &line, now, false).map_err(broken)?;
            tx.commit().map_err(broken)?;
            return Err(refused(line));
        }
        if let Some(row) = table.row(current, self.event, who) {
            if let Some((rule, why)) = table.broken_rule(&tx, row.to, self.key) {
                let line = format!(
                    "{} is {}: {} by {} may not go into {}: {rule}: {why}",
                    self.key,
                    current.map_or("without a state".into(), shown),
                    self.event,
                    self.by,
                    shown(row.to)
                );
                return park_refused(tx, self, &state, version, &line, now);
            }
            let why = self.why.unwrap_or(self.event);
            let next = version + 1;
            let job = self
                .job_kind
                .map(|kind| format!("{kind}-{}-{next}", self.key))
                .unwrap_or_default();
            tx.execute(
                "INSERT INTO states (tbl, key, state, version, since, \"by\", why, owner_job)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                 ON CONFLICT (tbl, key) DO UPDATE SET state = excluded.state, version = excluded.version,
                 since = excluded.since, \"by\" = excluded.\"by\", why = excluded.why, owner_job = excluded.owner_job,
                 parked = 0, parked_at = 0",
                params![self.tbl, self.key, row.to, next, now, self.by, why, job],
            )
            .map_err(broken)?;
            add_move(&tx, self, &state, row.to, next, now, why, false).map_err(broken)?;
            tx.commit().map_err(broken)?;
            tracing::info!(
                target: log::STATE_MACHINE,
                "{} {}: {} → {} by {} v{next} ({why})",
                self.tbl,
                self.key,
                current.map_or("no state".into(), shown),
                shown(row.to),
                self.by
            );
            return Ok(Moved::Moved {
                from: state,
                to: row.to.to_string(),
                version: next,
                job,
            });
        }
        if current.is_some_and(|now_in| table.leads_to(now_in, self.event, who)) {
            return Ok(Moved::Same { state, version });
        }
        let line = format!(
            "{} is {}: {} by {} is not a next step from there",
            self.key,
            current.map_or("without a state".into(), shown),
            self.event,
            self.by
        );
        park_refused(tx, self, &state, version, &line, now)
    }
}

/// A move with no row, or one that fails a rule: the key is parked with the line, and the refusal is the answer.
fn park_refused(
    tx: Transaction,
    call: &Call,
    state: &str,
    version: i64,
    line: &str,
    now: i64,
) -> Result<Moved, Failure> {
    refuse(&tx, call, state, version, line, now, true).map_err(broken)?;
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
            "INSERT INTO states (tbl, key, state, version, since, \"by\", why, parked, parked_at) VALUES (?1, ?2, '', 0, ?3, ?4, ?5, 1, ?3)
             ON CONFLICT (tbl, key) DO UPDATE SET parked = 1, parked_at = ?3, why = excluded.why",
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

impl KeyState {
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
                "SELECT tbl, key, state, version, since, \"by\", why, parked, owner_job FROM states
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
                    job: row.get(8)?,
                    waiting: String::new(),
                })
            })
            .map_err(broken)?;
        let mut states: Vec<KeyState> = rows.collect::<Result<_, _>>().map_err(broken)?;
        for state in &mut states {
            state.waiting = Self::waiting_of(conn, &state.key).map_err(broken)?;
        }
        Ok(states)
    }

    fn waiting_of(conn: &Connection, key: &str) -> rusqlite::Result<String> {
        let mut query = conn.prepare(
            "SELECT job, outcome FROM dones WHERE key = ?1 AND taken = 0 ORDER BY at, job",
        )?;
        let lines = query.query_map([key], |row| {
            Ok(format!(
                "done {} of {} waits for its turn",
                row.get::<_, String>(1)?,
                row.get::<_, String>(0)?
            ))
        })?;
        Ok(lines.collect::<rusqlite::Result<Vec<_>>>()?.join("; "))
    }
}

/// A kept key as one row.
pub struct Kept {
    pub state: String,
    pub version: i64,
    pub since: i64,
    pub job: String,
    pub parked: bool,
    /// When it was parked (seconds); 0: not parked, or parked before the time was kept.
    pub parked_at: i64,
    pub why: String,
}

impl Kept {
    /// The key's row, if it has one.
    pub fn read(conn: &Connection, tbl: &str, key: &str) -> Result<Option<Kept>, Failure> {
        conn.query_row(
            "SELECT state, version, since, owner_job, parked, why, parked_at FROM states WHERE tbl = ?1 AND key = ?2",
            params![tbl, key],
            |row| {
                Ok(Kept {
                    state: row.get(0)?,
                    version: row.get(1)?,
                    since: row.get(2)?,
                    job: row.get(3)?,
                    parked: row.get::<_, i64>(4)? != 0,
                    why: row.get(5)?,
                    parked_at: row.get(6)?,
                })
            },
        )
        .optional()
        .map_err(broken)
    }

    /// When the key first entered its state, counting a trip out to `via` and straight back as no break: the state's
    /// `since`, moved back to the entry before each such trip.
    pub fn held_since(
        &self,
        conn: &Connection,
        tbl: &str,
        key: &str,
        via: &str,
    ) -> Result<i64, Failure> {
        let mut query = conn
            .prepare(
                "SELECT frm, \"to\", at FROM moves WHERE tbl = ?1 AND key = ?2 AND refused = 0 AND version <= ?3
                 ORDER BY id DESC",
            )
            .map_err(broken)?;
        let steps: Vec<(String, String, i64)> = query
            .query_map(params![tbl, key, self.version], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?))
            })
            .map_err(broken)?
            .collect::<Result<_, _>>()
            .map_err(broken)?;
        let mut since = self.since;
        let Some(mut at) = steps.iter().position(|(_, to, _)| *to == self.state) else {
            return Ok(since);
        };
        // steps[at] entered the state; steps[at + 1] left it for `via`; steps[at + 2] is the entry before.
        while let [(from, ..), (out_from, out_to, _), (_, before, entered), ..] = &steps[at..] {
            if from != via || out_to != via || *out_from != self.state || *before != self.state {
                break;
            }
            since = *entered;
            at += 2;
        }
        Ok(since)
    }

    /// Delete everything kept for one key: its state, its moves and its picture. Ok(false): it had nothing.
    pub fn forget(conn: &mut Connection, tbl: &str, key: &str) -> Result<bool, Failure> {
        let tx = Store::write(conn).map_err(broken)?;
        let gone = delete_key(&tx, tbl, key).map_err(broken)?;
        tx.commit().map_err(broken)?;
        if gone {
            tracing::info!(target: log::STATE_MACHINE, "{tbl} {key}: forgotten");
        }
        Ok(gone)
    }

    /// The daily step: a key's rows go `keep_days` after its end state. Returns how many keys went.
    pub fn prune(
        conn: &mut Connection,
        reg: &Registry,
        now: i64,
        keep_days: u32,
    ) -> Result<usize, Failure> {
        let cutoff = now - i64::from(keep_days) * clock::DAY;
        let tx = Store::write(conn).map_err(broken)?;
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
}

/// The moves of one `event` that the door refused on `tbl`.
pub struct Refused<'a> {
    pub tbl: &'a str,
    pub event: &'a str,
}

/// The repair of a park: it loses the park and takes back the why of its last move that was not refused.
const UNPARK: &str = "UPDATE states SET parked = 0, parked_at = 0, why = COALESCE(
     (SELECT why FROM moves WHERE tbl = states.tbl AND key = states.key AND refused = 0
      ORDER BY id DESC LIMIT 1), '')";

/// One key of `tbl` and the line it is parked with.
pub struct ParkedLine<'a> {
    pub tbl: &'a str,
    pub key: &'a str,
    pub line: &'a str,
}

impl ParkedLine<'_> {
    /// Park a key that has a state, with one line on its row and in state-machine.log; nothing else changes.
    /// Ok(false): it is parked with that line already.
    pub fn park(&self, conn: &mut Connection) -> Result<bool, Failure> {
        let Self { tbl, key, line } = *self;
        let tx = Store::write(conn).map_err(broken)?;
        let changed = tx
            .execute(
                "UPDATE states SET parked = 1, parked_at = ?4, why = ?3 WHERE tbl = ?1 AND key = ?2 AND NOT (parked = 1 AND why = ?3)",
                params![tbl, key, line, clock::now()],
            )
            .map_err(broken)?;
        tx.commit().map_err(broken)?;
        if changed > 0 {
            tracing::info!(target: log::STATE_MACHINE, "{tbl} {key}: parked: {line}");
        }
        Ok(changed > 0)
    }

    /// When the key is still parked with exactly this line, it loses the park and takes back the why of its last move
    /// that was not refused. Ok(true): it did.
    pub fn unpark(&self, conn: &mut Connection) -> Result<bool, Failure> {
        let Self { tbl, key, line } = *self;
        let tx = Store::write(conn).map_err(broken)?;
        let changed = tx
            .execute(
                &format!("{UNPARK} WHERE tbl = ?1 AND key = ?2 AND parked = 1 AND why = ?3"),
                params![tbl, key, line],
            )
            .map_err(broken)?;
        tx.commit().map_err(broken)?;
        if changed > 0 {
            tracing::info!(target: log::STATE_MACHINE, "{tbl} {key}: unparked: {line}");
        }
        Ok(changed > 0)
    }
}

impl Refused<'_> {
    /// The repair of the rows these refusals parked, when no state after it can clear the park: each row still
    /// parked with that refusal's line loses the park and takes back the why of its last move that was not refused.
    /// Returns how many rows changed; run again, none.
    pub fn unpark(&self, conn: &mut Connection) -> Result<usize, Failure> {
        let (tbl, event) = (self.tbl, self.event);
        let tx = Store::write(conn).map_err(broken)?;
        let changed = tx
            .execute(
                &format!(
                    "{UNPARK} WHERE tbl = ?1 AND parked = 1 AND why =
                     (SELECT why FROM moves WHERE tbl = states.tbl AND key = states.key AND refused = 1
                      AND event = ?2 ORDER BY id DESC LIMIT 1)"
                ),
                params![tbl, event],
            )
            .map_err(broken)?;
        tx.commit().map_err(broken)?;
        if changed > 0 {
            tracing::info!(target: log::STATE_MACHINE, "{tbl}: {changed} unparked: a refused {event} parked them");
        }
        Ok(changed)
    }
}

const MOVE_COLUMNS: &str = "id, tbl, key, event, frm, \"to\", \"by\", at, why, version, refused";

fn move_row(row: &rusqlite::Row) -> rusqlite::Result<MoveRow> {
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
}

impl MoveRow {
    /// The moves made at or after `since` (seconds), oldest first.
    pub fn since(conn: &Connection, since: i64) -> Result<Vec<MoveRow>, Failure> {
        let mut query = conn
            .prepare(&format!(
                "SELECT {MOVE_COLUMNS} FROM moves WHERE at >= ?1 ORDER BY id"
            ))
            .map_err(broken)?;
        let rows = query.query_map([since], move_row).map_err(broken)?;
        rows.collect::<Result<_, _>>().map_err(broken)
    }

    /// The newest move of `key` on `tbl` that the door took (not a refused one), none when it never moved.
    pub fn last(conn: &Connection, tbl: &str, key: &str) -> Result<Option<MoveRow>, Failure> {
        conn.query_row(
            &format!(
                "SELECT {MOVE_COLUMNS} FROM moves WHERE tbl = ?1 AND key = ?2 AND refused = 0
             ORDER BY id DESC LIMIT 1"
            ),
            [tbl, key],
            move_row,
        )
        .optional()
        .map_err(broken)
    }

    /// The newest move of `event` on `key` of `tbl` that the door took, none when it never made that move.
    pub fn newest(
        conn: &Connection,
        tbl: &str,
        key: &str,
        event: &str,
    ) -> Result<Option<MoveRow>, Failure> {
        conn.query_row(
            &format!(
                "SELECT {MOVE_COLUMNS} FROM moves WHERE tbl = ?1 AND key = ?2 AND event = ?3 AND refused = 0
             ORDER BY id DESC LIMIT 1"
            ),
            [tbl, key, event],
            move_row,
        )
        .optional()
        .map_err(broken)
    }

    /// The newest `count` moves of `key` on `tbl` that the door took, oldest first.
    pub fn recent(
        conn: &Connection,
        tbl: &str,
        key: &str,
        count: usize,
    ) -> Result<Vec<MoveRow>, Failure> {
        let mut query = conn
            .prepare(&format!(
                "SELECT {MOVE_COLUMNS} FROM moves WHERE tbl = ?1 AND key = ?2 AND refused = 0
             ORDER BY id DESC LIMIT ?3"
            ))
            .map_err(broken)?;
        let rows = query
            .query_map(params![tbl, key, count as i64], move_row)
            .map_err(broken)?;
        let mut moves = rows.collect::<Result<Vec<_>, _>>().map_err(broken)?;
        moves.reverse();
        Ok(moves)
    }

    /// The moves the door took for `key` after its newest `event` move (all of them when it has none), oldest first.
    pub fn after_last(
        conn: &Connection,
        tbl: &str,
        key: &str,
        event: &str,
    ) -> Result<Vec<MoveRow>, Failure> {
        let mut query = conn
            .prepare(&format!(
                "SELECT {MOVE_COLUMNS} FROM moves WHERE tbl = ?1 AND key = ?2 AND refused = 0
                 AND id > COALESCE((SELECT MAX(id) FROM moves WHERE tbl = ?1 AND key = ?2 AND refused = 0 AND event = ?3), 0)
                 ORDER BY id"
            ))
            .map_err(broken)?;
        let rows = query
            .query_map([tbl, key, event], move_row)
            .map_err(broken)?;
        rows.collect::<Result<_, _>>().map_err(broken)
    }
}

pub(crate) fn delete_key(tx: &Transaction, tbl: &str, key: &str) -> rusqlite::Result<bool> {
    let args = params![tbl, key];
    tx.execute("DELETE FROM moves WHERE tbl = ?1 AND key = ?2", args)?;
    tx.execute("DELETE FROM pictures WHERE tbl = ?1 AND key = ?2", args)?;
    if tbl == "pr" {
        let items = crate::keep::items_like(key);
        for table in ["moves", "states"] {
            tx.execute(
                &format!("DELETE FROM {table} WHERE tbl = 'item' AND key LIKE ?1 ESCAPE '\\'"),
                [&items],
            )?;
        }
        for table in ["dones", "changes", "replies", "staged"] {
            tx.execute(&format!("DELETE FROM {table} WHERE key = ?1"), [key])?;
        }
        tx.execute("DELETE FROM items WHERE pr = ?1", [key])?;
    }
    Ok(tx.execute("DELETE FROM states WHERE tbl = ?1 AND key = ?2", args)? > 0)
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

#[cfg(test)]
#[path = "tests/door.rs"]
mod tests;
