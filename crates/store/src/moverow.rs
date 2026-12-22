use std::collections::HashMap;
use std::ops::Range;

use prw_types::clock;
use prw_types::failure::Failure;
use prw_types::loads::{Load, Loads};
use serde::Serialize;

use crate::store::{broken, params, AsRx, Row, Rx, SqlResult};

#[derive(Clone, Serialize)]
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

const MOVE_COLUMNS: &str = "id, tbl, key, event, frm, \"to\", \"by\", at, why, version, refused";

fn move_row(row: &Row) -> SqlResult<MoveRow> {
    Loads::note(Load::MoveRows);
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

    pub fn newest_first(conn: &impl AsRx, count: usize) -> Result<Vec<MoveRow>, Failure> {
        conn.as_rx()
            .query_map(
                &format!(
                    "SELECT {MOVE_COLUMNS} FROM moves WHERE refused = 0 ORDER BY id DESC LIMIT ?1"
                ),
                [i64::try_from(count).unwrap_or(i64::MAX)],
                move_row,
            )
            .map_err(broken)
    }

    pub fn of_key(conn: &impl AsRx, tbl: &str, key: &str) -> Result<Vec<MoveRow>, Failure> {
        conn.as_rx()
            .query_map(
                &format!(
                    "SELECT {MOVE_COLUMNS} FROM moves WHERE tbl = ?1 AND key = ?2 AND refused = 0 ORDER BY id"
                ),
                [tbl, key],
                move_row,
            )
            .map_err(broken)
    }

    pub fn last(conn: &impl AsRx, tbl: &str, key: &str) -> Result<Option<MoveRow>, Failure> {
        let rx = conn.as_rx();
        Self::shelved(&rx, tbl, |newest| {
            newest
                .get(key)
                .and_then(|events| events.values().max_by_key(|row| row.id))
                .cloned()
        })
        .unwrap_or_else(|| {
            rx.query_opt(
                &format!(
                    "SELECT {MOVE_COLUMNS} FROM moves WHERE tbl = ?1 AND key = ?2 AND refused = 0
                 ORDER BY id DESC LIMIT 1"
                ),
                [tbl, key],
                move_row,
            )
            .map_err(broken)
        })
    }

    pub fn newest(
        conn: &impl AsRx,
        tbl: &str,
        key: &str,
        event: &str,
    ) -> Result<Option<MoveRow>, Failure> {
        let rx = conn.as_rx();
        Self::shelved(&rx, tbl, |newest| {
            newest
                .get(key)
                .and_then(|events| events.get(event))
                .cloned()
        })
        .unwrap_or_else(|| {
            rx.query_opt(
                &format!(
                    "SELECT {MOVE_COLUMNS} FROM moves WHERE tbl = ?1 AND key = ?2 AND event = ?3 AND refused = 0
                 ORDER BY id DESC LIMIT 1"
                ),
                [tbl, key, event],
                move_row,
            )
            .map_err(broken)
        })
    }

    pub fn last_left(
        conn: &impl AsRx,
        tbl: &str,
        state: &str,
        keys: &Range<&str>,
    ) -> Result<Option<i64>, Failure> {
        conn.as_rx()
            .query_row(
                "SELECT max(at) FROM moves WHERE tbl = ?1 AND frm = ?2 AND key >= ?3 AND key < ?4 AND refused = 0",
                [tbl, state, keys.start, keys.end],
                |row| row.get(0),
            )
            .map_err(broken)
    }

    fn shelved<T>(
        rx: &Rx<'_>,
        tbl: &str,
        pick: impl FnOnce(&HashMap<String, HashMap<String, MoveRow>>) -> T,
    ) -> Option<Result<T, Failure>> {
        rx.shelved(&format!("moves:{tbl}"), || Self::newest_of(rx, tbl), pick)
    }

    fn newest_of(
        rx: &Rx<'_>,
        tbl: &str,
    ) -> Result<HashMap<String, HashMap<String, MoveRow>>, Failure> {
        let rows = rx
            .query_map(
                &format!(
                    "SELECT {MOVE_COLUMNS} FROM moves WHERE id IN
                     (SELECT MAX(id) FROM moves WHERE tbl = ?1 AND refused = 0 GROUP BY key, event)"
                ),
                [tbl],
                move_row,
            )
            .map_err(broken)?;
        let mut newest: HashMap<String, HashMap<String, MoveRow>> = HashMap::new();
        for row in rows {
            newest
                .entry(row.key.clone())
                .or_default()
                .insert(row.event.clone(), row);
        }
        Ok(newest)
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

#[cfg(test)]
#[path = "tests/moverow.rs"]
mod tests;
