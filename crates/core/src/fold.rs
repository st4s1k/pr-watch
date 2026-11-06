//! One PR under two names: a row kept under a repo's old long name (`acme/orders#202`) folds into the row under its
//! short name (`orders#202`). The old row ends and shows nowhere; a pass queued or kept for it goes; its marks (switches
//! and items) go to the short row when that row has none; a short row that does not exist yet is made from it.
use rusqlite::{params, Transaction};

use crate::keep::items_like;
use crate::wire::{usage, Failure};
use crate::{door, log, store};

fn broken(why: rusqlite::Error) -> Failure {
    usage(format!("pr-watch.db: {why}"))
}

/// Fold the PR kept under `from` into `to`. Ok(false): nothing was kept under `from`.
pub fn fold(conn: &mut rusqlite::Connection, from: &str, to: &str) -> Result<bool, Failure> {
    let tx = store::write(conn).map_err(broken)?;
    let kept: i64 = tx
        .query_row(
            "SELECT COUNT(*) FROM states WHERE tbl = 'pr' AND key = ?1",
            [from],
            |row| row.get(0),
        )
        .map_err(broken)?;
    if kept == 0 {
        return Ok(false);
    }
    forget_pass(&tx, from).map_err(broken)?;
    let has_row = exists(&tx, "states WHERE tbl = 'pr' AND key = ?1", to).map_err(broken)?;
    if has_row {
        copy_marks(&tx, from, to).map_err(broken)?;
    } else {
        rename(&tx, from, to).map_err(broken)?;
    }
    for table in ["switches", "staged"] {
        tx.execute(&format!("DELETE FROM {table} WHERE key = ?1"), [from])
            .map_err(broken)?;
    }
    door::delete_key(&tx, "pr", from).map_err(broken)?;
    tx.commit().map_err(broken)?;
    tracing::info!(target: log::STATE_MACHINE, "pr {from}: folded into {to}");
    Ok(true)
}

fn exists(tx: &Transaction, from_where: &str, key: &str) -> rusqlite::Result<bool> {
    let n: i64 = tx.query_row(
        &format!("SELECT COUNT(*) FROM {from_where}"),
        [key],
        |row| row.get(0),
    )?;
    Ok(n > 0)
}

/// The review pass of the old key, queued or kept, and every small note of it (its place in the queue among them).
fn forget_pass(tx: &Transaction, key: &str) -> rusqlite::Result<()> {
    for table in ["moves", "pictures", "states"] {
        tx.execute(
            &format!("DELETE FROM {table} WHERE tbl = 'pass' AND key = ?1"),
            [key],
        )?;
    }
    tx.execute(
        "DELETE FROM serve WHERE name LIKE 'note:%' AND substr(name, -(length(?1) + 1)) = ':' || ?1",
        [key],
    )?;
    Ok(())
}

/// The marks of `from` go to `to` when `to` has none of that kind.
fn copy_marks(tx: &Transaction, from: &str, to: &str) -> rusqlite::Result<()> {
    if !exists(tx, "switches WHERE key = ?1", to)? {
        tx.execute(
            "INSERT INTO switches SELECT ?2, name, value FROM switches WHERE key = ?1",
            params![from, to],
        )?;
    }
    if !exists(tx, "items WHERE pr = ?1", to)? {
        tx.execute(
            "INSERT INTO items SELECT ?2, item, kind FROM items WHERE pr = ?1",
            params![from, to],
        )?;
        for table in ["states", "moves"] {
            tx.execute(
                &format!(
                    "UPDATE {table} SET key = ?2 || substr(key, length(?1) + 1) WHERE tbl = 'item' AND key LIKE ?3 ESCAPE '\\'"
                ),
                params![from, to, items_like(from)],
            )?;
        }
    }
    Ok(())
}

/// `to` has no row: everything kept under `from` is now kept under `to`.
fn rename(tx: &Transaction, from: &str, to: &str) -> rusqlite::Result<()> {
    for table in ["states", "moves", "pictures"] {
        tx.execute(
            &format!("UPDATE OR IGNORE {table} SET key = ?2 WHERE tbl = 'pr' AND key = ?1"),
            params![from, to],
        )?;
    }
    for table in ["dones", "changes", "staged", "switches"] {
        tx.execute(
            &format!("UPDATE OR IGNORE {table} SET key = ?2 WHERE key = ?1"),
            params![from, to],
        )?;
    }
    tx.execute(
        "UPDATE OR IGNORE items SET pr = ?2 WHERE pr = ?1",
        params![from, to],
    )?;
    for table in ["states", "moves"] {
        tx.execute(
            &format!(
                "UPDATE OR IGNORE {table} SET key = ?2 || substr(key, length(?1) + 1) WHERE tbl = 'item' AND key LIKE ?3 ESCAPE '\\'"
            ),
            params![from, to, items_like(from)],
        )?;
    }
    Ok(())
}
