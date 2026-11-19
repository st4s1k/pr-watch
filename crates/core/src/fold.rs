//! One PR under two names: a row kept under a repo's old long name (`acme/orders#202`) folds into the row under its
//! short name (`orders#202`). The old row ends and shows nowhere; a pass queued or kept for it goes; its marks (switches
//! and items) go to the short row when that row has none; a short row that does not exist yet is made from it.
use rusqlite::{params, Connection, Transaction};

use crate::keep::items_like;
use crate::store::{broken, Store};
use crate::wire::Failure;
use crate::{door, log};

pub struct Fold<'t> {
    tx: Transaction<'t>,
}

impl Fold<'_> {
    /// Fold the PR kept under `from` into `to`. Ok(false): nothing was kept under `from`.
    pub fn run(conn: &mut Connection, from: &str, to: &str) -> Result<bool, Failure> {
        let fold = Fold {
            tx: Store::write(conn).map_err(broken)?,
        };
        let kept: i64 = fold
            .tx
            .query_row(
                "SELECT COUNT(*) FROM states WHERE tbl = 'pr' AND key = ?1",
                [from],
                |row| row.get(0),
            )
            .map_err(broken)?;
        if kept == 0 {
            return Ok(false);
        }
        fold.forget_pass(from).map_err(broken)?;
        let has_row = fold
            .exists("states WHERE tbl = 'pr' AND key = ?1", to)
            .map_err(broken)?;
        if has_row {
            fold.copy_marks(from, to).map_err(broken)?;
        } else {
            fold.rename(from, to).map_err(broken)?;
        }
        for table in ["switches", "staged"] {
            fold.tx
                .execute(&format!("DELETE FROM {table} WHERE key = ?1"), [from])
                .map_err(broken)?;
        }
        door::delete_key(&fold.tx, "pr", from).map_err(broken)?;
        fold.tx.commit().map_err(broken)?;
        tracing::info!(target: log::STATE_MACHINE, "pr {from}: folded into {to}");
        Ok(true)
    }

    fn exists(&self, from_where: &str, key: &str) -> rusqlite::Result<bool> {
        let n: i64 = self.tx.query_row(
            &format!("SELECT COUNT(*) FROM {from_where}"),
            [key],
            |row| row.get(0),
        )?;
        Ok(n > 0)
    }

    /// The review pass of the old key, queued or kept, and every small note of it (its place in the queue among them).
    fn forget_pass(&self, key: &str) -> rusqlite::Result<()> {
        for table in ["moves", "pictures", "states"] {
            self.tx.execute(
                &format!("DELETE FROM {table} WHERE tbl = 'pass' AND key = ?1"),
                [key],
            )?;
        }
        self.tx.execute(
            "DELETE FROM serve WHERE name LIKE 'note:%' AND substr(name, -(length(?1) + 1)) = ':' || ?1",
            [key],
        )?;
        Ok(())
    }

    /// The marks of `from` go to `to` when `to` has none of that kind.
    fn copy_marks(&self, from: &str, to: &str) -> rusqlite::Result<()> {
        if !self.exists("switches WHERE key = ?1", to)? {
            self.tx.execute(
                "INSERT INTO switches SELECT ?2, name, value FROM switches WHERE key = ?1",
                params![from, to],
            )?;
        }
        if !self.exists("items WHERE pr = ?1", to)? {
            self.tx.execute(
                "INSERT INTO items SELECT ?2, item, kind FROM items WHERE pr = ?1",
                params![from, to],
            )?;
            for table in ["states", "moves"] {
                self.tx.execute(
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
    fn rename(&self, from: &str, to: &str) -> rusqlite::Result<()> {
        for table in ["states", "moves", "pictures"] {
            self.tx.execute(
                &format!("UPDATE OR IGNORE {table} SET key = ?2 WHERE tbl = 'pr' AND key = ?1"),
                params![from, to],
            )?;
        }
        for table in ["dones", "changes", "staged", "switches"] {
            self.tx.execute(
                &format!("UPDATE OR IGNORE {table} SET key = ?2 WHERE key = ?1"),
                params![from, to],
            )?;
        }
        self.tx.execute(
            "UPDATE OR IGNORE items SET pr = ?2 WHERE pr = ?1",
            params![from, to],
        )?;
        for table in ["states", "moves"] {
            self.tx.execute(
                &format!(
                    "UPDATE OR IGNORE {table} SET key = ?2 || substr(key, length(?1) + 1) WHERE tbl = 'item' AND key LIKE ?3 ESCAPE '\\'"
                ),
                params![from, to, items_like(from)],
            )?;
        }
        Ok(())
    }
}
