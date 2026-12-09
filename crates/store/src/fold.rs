use crate::door;
use crate::keep::items_like;
use crate::store::{broken, params, Db, SqlResult, Tx};
use prw_core::log;
use prw_types::failure::Failure;

pub struct Fold<'t> {
    tx: &'t Tx<'t>,
}

impl Fold<'_> {
    pub fn run(conn: &mut Db, from: &str, to: &str) -> Result<bool, Failure> {
        let folded = conn
            .write(|tx| Fold { tx }.fold(from, to))
            .map_err(broken)?;
        if folded {
            tracing::info!(target: log::STATE_MACHINE, "pr {from}: folded into {to}");
        }
        Ok(folded)
    }

    fn fold(&self, from: &str, to: &str) -> SqlResult<bool> {
        let kept: i64 = self.tx.query_row(
            "SELECT COUNT(*) FROM states WHERE tbl = 'pr' AND key = ?1",
            [from],
            |row| row.get(0),
        )?;
        if kept == 0 {
            return Ok(false);
        }
        self.forget_pass(from)?;
        if self.exists("states WHERE tbl = 'pr' AND key = ?1", to)? {
            self.copy_marks(from, to)?;
        } else {
            self.rename(from, to)?;
        }
        for table in ["switches", "staged"] {
            self.tx
                .exec(&format!("DELETE FROM {table} WHERE key = ?1"), [from])?;
        }
        door::delete_key(self.tx, "pr", from)?;
        Ok(true)
    }

    fn exists(&self, from_where: &str, key: &str) -> SqlResult<bool> {
        let n: i64 = self.tx.query_row(
            &format!("SELECT COUNT(*) FROM {from_where}"),
            [key],
            |row| row.get(0),
        )?;
        Ok(n > 0)
    }

    fn forget_pass(&self, key: &str) -> SqlResult<()> {
        for table in ["moves", "pictures", "states"] {
            self.tx.exec(
                &format!("DELETE FROM {table} WHERE tbl = 'pass' AND key = ?1"),
                [key],
            )?;
        }
        self.tx.exec(
            "DELETE FROM serve WHERE name LIKE 'note:%' AND substr(name, -(length(?1) + 1)) = ':' || ?1",
            [key],
        )?;
        Ok(())
    }

    fn copy_marks(&self, from: &str, to: &str) -> SqlResult<()> {
        if !self.exists("switches WHERE key = ?1", to)? {
            self.tx.exec(
                "INSERT INTO switches SELECT ?2, name, value FROM switches WHERE key = ?1",
                params![from, to],
            )?;
        }
        if !self.exists("items WHERE pr = ?1", to)? {
            self.tx.exec(
                "INSERT INTO items SELECT ?2, item, kind FROM items WHERE pr = ?1",
                params![from, to],
            )?;
            for table in ["states", "moves"] {
                self.tx.exec(
                    &format!(
                        "UPDATE {table} SET key = ?2 || substr(key, length(?1) + 1) WHERE tbl = 'item' AND key LIKE ?3 ESCAPE '\\'"
                    ),
                    params![from, to, items_like(from)],
                )?;
            }
        }
        Ok(())
    }

    fn rename(&self, from: &str, to: &str) -> SqlResult<()> {
        for table in ["states", "moves", "pictures"] {
            self.tx.exec(
                &format!("UPDATE OR IGNORE {table} SET key = ?2 WHERE tbl = 'pr' AND key = ?1"),
                params![from, to],
            )?;
        }
        for table in ["dones", "changes", "staged", "switches"] {
            self.tx.exec(
                &format!("UPDATE OR IGNORE {table} SET key = ?2 WHERE key = ?1"),
                params![from, to],
            )?;
        }
        self.tx.exec(
            "UPDATE OR IGNORE items SET pr = ?2 WHERE pr = ?1",
            params![from, to],
        )?;
        for table in ["states", "moves"] {
            self.tx.exec(
                &format!(
                    "UPDATE OR IGNORE {table} SET key = ?2 || substr(key, length(?1) + 1) WHERE tbl = 'item' AND key LIKE ?3 ESCAPE '\\'"
                ),
                params![from, to, items_like(from)],
            )?;
        }
        Ok(())
    }
}
