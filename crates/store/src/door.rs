use crate::keep::{self, Say};
use crate::registry::Registry;
use crate::store::{broken, params, AsRx, Db, Row, Rx, SqlResult, Tx};
use prw_core::log;
use prw_core::state::State;
use prw_core::table::{TableDef, Who};
use prw_types::clock;
use prw_types::failure::{refused, stale, usage, Failure};
use serde::Serialize;

pub use crate::doormachine::{Advance, Machine};

pub struct Call<'a> {
    pub tbl: &'a str,
    pub key: &'a str,
    pub event: &'a str,
    pub by: &'a str,
    pub version: Option<i64>,
    pub why: Option<&'a str>,
    pub job_kind: Option<&'a str>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Moved {
    Moved {
        from: String,
        to: String,
        version: i64,
        job: String,
    },
    Same {
        state: String,
        version: i64,
    },
}

pub const LEFT_BY_HAND: &str = "left-by-hand";

pub struct StateRow {
    pub tbl: String,
    pub key: String,
    pub state: String,
    pub since: i64,
    pub parked: bool,
    pub parked_at: i64,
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
    pub job: String,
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

#[must_use = "a sent move tells its line once the transaction commits"]
pub struct Sent {
    answer: Result<Moved, Failure>,
    line: Option<String>,
}

impl Sent {
    pub fn answer(&self) -> &Result<Moved, Failure> {
        &self.answer
    }

    pub fn told(self) -> Result<Moved, Failure> {
        if let Some(line) = self.line {
            tracing::info!(target: log::STATE_MACHINE, "{line}");
        }
        self.answer
    }
}

impl Call<'_> {
    pub fn send(&self, conn: &mut Db, reg: &Registry, now: i64) -> Result<Moved, Failure> {
        conn.write(|tx| self.apply(tx, reg, now, None))?.told()
    }

    pub fn send_at(
        &self,
        conn: &mut Db,
        reg: &Registry,
        now: i64,
        read: i64,
    ) -> Result<Moved, Failure> {
        conn.write(|tx| self.apply(tx, reg, now, Some(read)))?
            .told()
    }

    pub fn apply(
        &self,
        tx: &Tx<'_>,
        reg: &Registry,
        now: i64,
        read: Option<i64>,
    ) -> Result<Sent, Failure> {
        let table = reg.table(self.tbl).ok_or_else(|| {
            usage(format!(
                "no table {}: the tables are {}",
                self.tbl,
                reg.names().join(", ")
            ))
        })?;
        let who =
            Who::of(self.by).ok_or_else(|| usage("--by is you, app, check or session:<id>"))?;
        self.decide(tx, reg, table, who, now, read)
    }

    fn decide(
        &self,
        tx: &Tx<'_>,
        reg: &Registry,
        table: &TableDef,
        who: Who,
        now: i64,
        read: Option<i64>,
    ) -> Result<Sent, Failure> {
        let kept: Option<(String, i64)> = tx.query_opt(
            "SELECT state, version FROM states WHERE tbl = ?1 AND key = ?2",
            params![self.tbl, self.key],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        let (state, version) = kept.unwrap_or_default();
        let current = (!state.is_empty()).then_some(state.as_str());
        let shown = |id: &str| {
            table
                .state(id)
                .map_or(id.to_string(), |s| s.word.to_string())
        };

        if let Some(asked) = self.version.filter(|asked| *asked != version) {
            let line = format!(
                "{} is at version {version}, not {asked}: read it again",
                self.key
            );
            refuse(tx, self, &state, version, &line, now, false)?;
            return Ok(Sent {
                answer: Err(refused(line)),
                line: None,
            });
        }
        if let Some(read) = read.filter(|read| *read != version) {
            let line = format!(
                "{} {}: {} by {} not sent: read at v{read}, now v{version}",
                self.tbl, self.key, self.event, self.by
            );
            return Ok(Sent {
                answer: Err(stale(&line)),
                line: Some(line),
            });
        }
        if let Some(row) = table.row(current, self.event, who) {
            if let Some((rule, why)) = reg.broken_rule(&tx.rx(), self.tbl, row.to, self.key) {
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
            tx.exec(
                "INSERT INTO states (tbl, key, state, version, since, \"by\", why, owner_job)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                 ON CONFLICT (tbl, key) DO UPDATE SET state = excluded.state, version = excluded.version,
                 since = excluded.since, \"by\" = excluded.\"by\", why = excluded.why, owner_job = excluded.owner_job,
                 parked = 0, parked_at = 0",
                params![self.tbl, self.key, row.to, next, now, self.by, why, job],
            )?;
            add_move(tx, self, &state, Some(row.to), next, now, why)?;
            return Ok(Sent {
                line: Some(format!(
                    "{} {}: {} → {} by {} v{next} ({why})",
                    self.tbl,
                    self.key,
                    current.map_or("no state".into(), shown),
                    shown(row.to),
                    self.by
                )),
                answer: Ok(Moved::Moved {
                    from: state,
                    to: row.to.to_string(),
                    version: next,
                    job,
                }),
            });
        }
        if current.is_some_and(|now_in| table.leads_to(now_in, self.event, who)) {
            return Ok(Sent {
                answer: Ok(Moved::Same { state, version }),
                line: None,
            });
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

fn park_refused(
    tx: &Tx<'_>,
    call: &Call,
    state: &str,
    version: i64,
    line: &str,
    now: i64,
) -> Result<Sent, Failure> {
    refuse(tx, call, state, version, line, now, true)?;
    Ok(Sent {
        answer: Err(refused(line)),
        line: Some(format!(
            "{} {}: refused, parked: {line}",
            call.tbl, call.key
        )),
    })
}

fn refuse(
    tx: &Tx<'_>,
    call: &Call,
    state: &str,
    version: i64,
    line: &str,
    now: i64,
    park: bool,
) -> SqlResult<()> {
    if park {
        tx.exec(
            "INSERT INTO states (tbl, key, state, version, since, \"by\", why, parked, parked_at) VALUES (?1, ?2, '', 0, ?3, ?4, ?5, 1, ?3)
             ON CONFLICT (tbl, key) DO UPDATE SET parked = 1, parked_at = ?3, why = excluded.why",
            params![call.tbl, call.key, now, call.by, line],
        )?;
    }
    add_move(tx, call, state, None, version, now, line)
}

fn add_move(
    tx: &Tx<'_>,
    call: &Call,
    from: &str,
    to: Option<&str>,
    version: i64,
    now: i64,
    why: &str,
) -> SqlResult<()> {
    tx.exec(
        "INSERT INTO moves (tbl, key, event, frm, \"to\", \"by\", at, why, version, refused)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            call.tbl,
            call.key,
            call.event,
            from,
            to.unwrap_or(""),
            call.by,
            now,
            why,
            version,
            to.is_none()
        ],
    )
    .map(|_| ())
}

impl StateRow {
    pub fn list(conn: &impl AsRx) -> Result<Vec<StateRow>, Failure> {
        conn.as_rx()
            .query_map(
                "SELECT tbl, key, state, since, parked, parked_at FROM states ORDER BY tbl, key",
                [],
                |row| {
                    Ok(StateRow {
                        tbl: row.get(0)?,
                        key: row.get(1)?,
                        state: row.get(2)?,
                        since: row.get(3)?,
                        parked: row.get::<_, i64>(4)? != 0,
                        parked_at: row.get(5)?,
                    })
                },
            )
            .map_err(broken)
    }
}

impl KeyState {
    pub fn list(
        conn: &impl AsRx,
        reg: &Registry,
        tbl: Option<&str>,
    ) -> Result<Vec<KeyState>, Failure> {
        if let Some(name) = tbl.filter(|name| reg.table(name).is_none()) {
            return Err(usage(format!(
                "no table {name}: the tables are {}",
                reg.names().join(", ")
            )));
        }
        let rx = conn.as_rx();
        let mut states: Vec<KeyState> = rx
            .query_map(
                "SELECT tbl, key, state, version, since, \"by\", why, parked, owner_job FROM states
                 WHERE ?1 IS NULL OR tbl = ?1 ORDER BY tbl, key",
                [tbl],
                |row| {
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
                },
            )
            .map_err(broken)?;
        for state in &mut states {
            state.waiting = Self::waiting_of(&rx, &state.key).map_err(broken)?;
            let by_hand = state.tbl == "step"
                && state.state == "done"
                && keep::note_get_rx(&rx, LEFT_BY_HAND, &state.key)
                    .ok()
                    .flatten()
                    .is_some();
            if by_hand {
                state.owner = "you".into();
            }
        }
        Ok(states)
    }

    fn waiting_of(rx: &Rx<'_>, key: &str) -> SqlResult<String> {
        let lines = rx.query_map(
            "SELECT job, outcome FROM dones WHERE key = ?1 AND taken = 0 ORDER BY at, job",
            [key],
            |row| {
                Ok(format!(
                    "done {} of {} waits for its turn",
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(0)?
                ))
            },
        )?;
        Ok(lines.join("; "))
    }
}

#[derive(Clone)]
pub struct Kept {
    pub state: String,
    pub version: i64,
    pub since: i64,
    pub job: String,
    pub parked: bool,
    pub parked_at: i64,
    pub why: String,
}

impl Kept {
    pub fn read(conn: &impl AsRx, tbl: &str, key: &str) -> Result<Option<Kept>, Failure> {
        conn.as_rx()
            .query_opt(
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
            .map_err(broken)
    }

    pub fn table(conn: &impl AsRx, tbl: &str) -> Result<Vec<(String, Kept)>, Failure> {
        conn.as_rx()
            .query_map(
                "SELECT key, state, version, since, owner_job, parked, why, parked_at FROM states WHERE tbl = ?1",
                [tbl],
                |row| {
                    Ok((
                        row.get(0)?,
                        Kept {
                            state: row.get(1)?,
                            version: row.get(2)?,
                            since: row.get(3)?,
                            job: row.get(4)?,
                            parked: row.get::<_, i64>(5)? != 0,
                            why: row.get(6)?,
                            parked_at: row.get(7)?,
                        },
                    ))
                },
            )
            .map_err(broken)
    }

    pub fn held_since(
        &self,
        conn: &impl AsRx,
        tbl: &str,
        key: &str,
        via: &str,
    ) -> Result<i64, Failure> {
        let steps: Vec<(String, String, i64)> = conn
            .as_rx()
            .query_map(
                "SELECT frm, \"to\", at FROM moves WHERE tbl = ?1 AND key = ?2 AND refused = 0 AND version <= ?3
                 ORDER BY id DESC",
                params![tbl, key, self.version],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .map_err(broken)?;
        let mut since = self.since;
        let Some(mut at) = steps.iter().position(|(_, to, _)| *to == self.state) else {
            return Ok(since);
        };
        while let [(from, ..), (out_from, out_to, _), (_, before, entered), ..] = &steps[at..] {
            if from != via || out_to != via || *out_from != self.state || *before != self.state {
                break;
            }
            since = *entered;
            at += 2;
        }
        Ok(since)
    }

    pub fn forget(conn: &mut Db, tbl: &str, key: &str) -> Result<bool, Failure> {
        let gone = conn.write(|tx| delete_key(tx, tbl, key)).map_err(broken)?;
        if gone {
            tracing::info!(target: log::STATE_MACHINE, "{tbl} {key}: forgotten");
        }
        Ok(gone)
    }

    pub fn rename_state(
        conn: &mut Db,
        tbl: &str,
        key: &str,
        from: &str,
        to: &str,
    ) -> Result<bool, Failure> {
        let moved = conn
            .write(|tx| {
                tx.exec(
                    "UPDATE states SET state = ?1 WHERE tbl = ?2 AND key = ?3 AND state = ?4",
                    params![to, tbl, key, from],
                )
            })
            .map_err(broken)?;
        Ok(moved > 0)
    }

    pub fn prune(
        conn: &mut Db,
        reg: &Registry,
        now: i64,
        keep_days: u32,
    ) -> Result<usize, Failure> {
        let cutoff = now - i64::from(keep_days) * clock::DAY;
        let gone = conn
            .write(|tx| {
                let mut gone = Vec::new();
                for table in reg.tables().iter().filter(|one| one.name != Say::TABLE) {
                    gone.extend(ended_before(tx, table, cutoff)?);
                }
                for (tbl, key) in &gone {
                    delete_key(tx, tbl, key)?;
                }
                Ok::<_, crate::store::SqlError>(gone)
            })
            .map_err(broken)?;
        for (tbl, key) in &gone {
            tracing::info!(target: log::STATE_MACHINE, "{tbl} {key}: forgotten, {keep_days} days after its end");
        }
        Ok(gone.len())
    }
}

pub struct Refused<'a> {
    pub tbl: &'a str,
    pub event: &'a str,
}

const UNPARK: &str = "UPDATE states SET parked = 0, parked_at = 0, why = COALESCE(
     (SELECT why FROM moves WHERE tbl = states.tbl AND key = states.key AND refused = 0
      ORDER BY id DESC LIMIT 1), '')";

pub struct ParkedLine<'a> {
    pub tbl: &'a str,
    pub key: &'a str,
    pub line: &'a str,
}

impl ParkedLine<'_> {
    pub fn park(&self, conn: &mut Db) -> Result<bool, Failure> {
        let Self { tbl, key, line } = *self;
        let changed = conn
            .write(|tx| {
                tx.exec(
                    "UPDATE states SET parked = 1, parked_at = ?4, why = ?3 WHERE tbl = ?1 AND key = ?2 AND NOT (parked = 1 AND why = ?3)",
                    params![tbl, key, line, clock::now()],
                )
            })
            .map_err(broken)?;
        if changed > 0 {
            tracing::info!(target: log::STATE_MACHINE, "{tbl} {key}: parked: {line}");
        }
        Ok(changed > 0)
    }

    pub fn unpark(&self, conn: &mut Db) -> Result<bool, Failure> {
        let Self { tbl, key, line } = *self;
        let changed = conn
            .write(|tx| {
                tx.exec(
                    &format!("{UNPARK} WHERE tbl = ?1 AND key = ?2 AND parked = 1 AND why = ?3"),
                    params![tbl, key, line],
                )
            })
            .map_err(broken)?;
        if changed > 0 {
            tracing::info!(target: log::STATE_MACHINE, "{tbl} {key}: unparked: {line}");
        }
        Ok(changed > 0)
    }
}

impl Refused<'_> {
    pub fn unpark(&self, conn: &mut Db) -> Result<usize, Failure> {
        let (tbl, event) = (self.tbl, self.event);
        let changed = conn
            .write(|tx| {
                tx.exec(
                    &format!(
                        "{UNPARK} WHERE tbl = ?1 AND parked = 1 AND why =
                     (SELECT why FROM moves WHERE tbl = states.tbl AND key = states.key AND refused = 1
                      AND event = ?2 ORDER BY id DESC LIMIT 1)"
                    ),
                    params![tbl, event],
                )
            })
            .map_err(broken)?;
        if changed > 0 {
            tracing::info!(target: log::STATE_MACHINE, "{tbl}: {changed} unparked: a refused {event} parked them");
        }
        Ok(changed)
    }
}

const MOVE_COLUMNS: &str = "id, tbl, key, event, frm, \"to\", \"by\", at, why, version, refused";

fn move_row(row: &Row) -> SqlResult<MoveRow> {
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
    pub fn since(conn: &impl AsRx, since: i64) -> Result<Vec<MoveRow>, Failure> {
        conn.as_rx()
            .query_map(
                &format!("SELECT {MOVE_COLUMNS} FROM moves WHERE at >= ?1 ORDER BY id"),
                [since],
                move_row,
            )
            .map_err(broken)
    }

    pub fn last(conn: &impl AsRx, tbl: &str, key: &str) -> Result<Option<MoveRow>, Failure> {
        conn.as_rx()
            .query_opt(
                &format!(
                    "SELECT {MOVE_COLUMNS} FROM moves WHERE tbl = ?1 AND key = ?2 AND refused = 0
                 ORDER BY id DESC LIMIT 1"
                ),
                [tbl, key],
                move_row,
            )
            .map_err(broken)
    }

    pub fn newest(
        conn: &impl AsRx,
        tbl: &str,
        key: &str,
        event: &str,
    ) -> Result<Option<MoveRow>, Failure> {
        conn.as_rx()
            .query_opt(
                &format!(
                    "SELECT {MOVE_COLUMNS} FROM moves WHERE tbl = ?1 AND key = ?2 AND event = ?3 AND refused = 0
                 ORDER BY id DESC LIMIT 1"
                ),
                [tbl, key, event],
                move_row,
            )
            .map_err(broken)
    }

    pub fn recent(
        conn: &impl AsRx,
        tbl: &str,
        key: &str,
        count: usize,
    ) -> Result<Vec<MoveRow>, Failure> {
        let mut moves = conn
            .as_rx()
            .query_map(
                &format!(
                    "SELECT {MOVE_COLUMNS} FROM moves WHERE tbl = ?1 AND key = ?2 AND refused = 0
                 ORDER BY id DESC LIMIT ?3"
                ),
                params![tbl, key, i64::try_from(count).unwrap_or(i64::MAX)],
                move_row,
            )
            .map_err(broken)?;
        moves.reverse();
        Ok(moves)
    }

    pub fn entries(conn: &impl AsRx, tbl: &str, key: &str, to: &str) -> Result<u64, Failure> {
        conn.as_rx()
            .query_row(
                "SELECT COUNT(*) FROM moves WHERE tbl = ?1 AND key = ?2 AND \"to\" = ?3 AND refused = 0",
                params![tbl, key, to],
                |row| row.get::<_, i64>(0),
            )
            .map(|count| u64::try_from(count).unwrap_or(0))
            .map_err(broken)
    }

    pub fn after_last(
        conn: &impl AsRx,
        tbl: &str,
        key: &str,
        event: &str,
    ) -> Result<Vec<MoveRow>, Failure> {
        conn.as_rx()
            .query_map(
                &format!(
                    "SELECT {MOVE_COLUMNS} FROM moves WHERE tbl = ?1 AND key = ?2 AND refused = 0
                     AND id > COALESCE((SELECT MAX(id) FROM moves WHERE tbl = ?1 AND key = ?2 AND refused = 0 AND event = ?3), 0)
                     ORDER BY id"
                ),
                [tbl, key, event],
                move_row,
            )
            .map_err(broken)
    }
}

pub(crate) fn delete_key(tx: &Tx<'_>, tbl: &str, key: &str) -> SqlResult<bool> {
    let args = params![tbl, key];
    tx.exec("DELETE FROM moves WHERE tbl = ?1 AND key = ?2", args)?;
    tx.exec("DELETE FROM pictures WHERE tbl = ?1 AND key = ?2", args)?;
    if tbl == "pr" {
        let items = crate::keep::items_like(key);
        for entry in crate::fold::PR_TABLES.iter().filter(|e| e.delete) {
            let table = entry.table;
            match entry.key {
                crate::fold::PrKey::Tbl(t) => {
                    tx.exec(
                        &format!("DELETE FROM {table} WHERE tbl = ?1 AND key = ?2"),
                        params![t, key],
                    )?;
                }
                crate::fold::PrKey::Prefix(t) => {
                    tx.exec(
                        &format!("DELETE FROM {table} WHERE tbl = ?1 AND key LIKE ?2 ESCAPE '\\'"),
                        params![t, &items],
                    )?;
                }
                crate::fold::PrKey::Key => {
                    tx.exec(&format!("DELETE FROM {table} WHERE key = ?1"), [key])?;
                }
                crate::fold::PrKey::Pr => {
                    tx.exec(&format!("DELETE FROM {table} WHERE pr = ?1"), [key])?;
                }
            }
        }
    }
    Ok(tx.exec("DELETE FROM states WHERE tbl = ?1 AND key = ?2", args)? > 0)
}

fn ended_before(tx: &Tx<'_>, table: &TableDef, cutoff: i64) -> SqlResult<Vec<(String, String)>> {
    let mut found = Vec::new();
    let rx = tx.rx();
    for state in table.states.iter().filter(|state| state.end) {
        let keys = rx.query_map(
            "SELECT key FROM states WHERE tbl = ?1 AND state = ?2 AND since < ?3",
            params![table.name, state.id, cutoff],
            |row| row.get::<_, String>(0),
        )?;
        for key in keys {
            found.push((table.name.to_string(), key));
        }
    }
    Ok(found)
}

#[cfg(test)]
#[path = "tests/door.rs"]
mod tests;
