use crate::door;
use crate::keep::items_like;
use crate::store::{broken, params, Db, SqlResult, Tx};
use prw_core::log;
use prw_types::failure::Failure;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PrKey {
    Tbl(&'static str),
    Prefix(&'static str),
    Key,
    Pr,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PrTable {
    pub(crate) table: &'static str,
    pub(crate) key: PrKey,
    pub(crate) delete: bool,
    pub(crate) copy_on_merge: bool,
}

pub(crate) const PR_TABLES: &[PrTable] = &[
    PrTable {
        table: "states",
        key: PrKey::Tbl("pr"),
        delete: false,
        copy_on_merge: false,
    },
    PrTable {
        table: "moves",
        key: PrKey::Tbl("pr"),
        delete: false,
        copy_on_merge: false,
    },
    PrTable {
        table: "pictures",
        key: PrKey::Tbl("pr"),
        delete: false,
        copy_on_merge: false,
    },
    PrTable {
        table: "states",
        key: PrKey::Prefix("item"),
        delete: true,
        copy_on_merge: false,
    },
    PrTable {
        table: "moves",
        key: PrKey::Prefix("item"),
        delete: true,
        copy_on_merge: false,
    },
    PrTable {
        table: "states",
        key: PrKey::Prefix("say"),
        delete: true,
        copy_on_merge: true,
    },
    PrTable {
        table: "moves",
        key: PrKey::Prefix("say"),
        delete: true,
        copy_on_merge: true,
    },
    PrTable {
        table: "dones",
        key: PrKey::Key,
        delete: true,
        copy_on_merge: false,
    },
    PrTable {
        table: "changes",
        key: PrKey::Key,
        delete: true,
        copy_on_merge: false,
    },
    PrTable {
        table: "staged",
        key: PrKey::Key,
        delete: true,
        copy_on_merge: false,
    },
    PrTable {
        table: "switches",
        key: PrKey::Key,
        delete: false,
        copy_on_merge: false,
    },
    PrTable {
        table: "replies",
        key: PrKey::Key,
        delete: true,
        copy_on_merge: true,
    },
    PrTable {
        table: "items",
        key: PrKey::Pr,
        delete: true,
        copy_on_merge: false,
    },
    PrTable {
        table: "sessions",
        key: PrKey::Pr,
        delete: false,
        copy_on_merge: true,
    },
    PrTable {
        table: "pr_links",
        key: PrKey::Pr,
        delete: false,
        copy_on_merge: true,
    },
];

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
        for entry in PR_TABLES.iter().filter(|e| e.copy_on_merge) {
            self.move_entry(entry, from, to)?;
        }
        Ok(())
    }

    fn rename(&self, from: &str, to: &str) -> SqlResult<()> {
        for entry in PR_TABLES {
            self.move_entry(entry, from, to)?;
        }
        Ok(())
    }

    fn move_entry(&self, entry: &PrTable, from: &str, to: &str) -> SqlResult<()> {
        let table = entry.table;
        match entry.key {
            PrKey::Tbl(tbl) => {
                self.tx.exec(
                    &format!("UPDATE OR IGNORE {table} SET key = ?2 WHERE tbl = ?3 AND key = ?1"),
                    params![from, to, tbl],
                )?;
            }
            PrKey::Prefix(tbl) => {
                self.tx.exec(
                    &format!(
                        "UPDATE OR IGNORE {table} SET key = ?2 || substr(key, length(?1) + 1) WHERE tbl = ?3 AND key LIKE ?4 ESCAPE '\\'"
                    ),
                    params![from, to, tbl, items_like(from)],
                )?;
            }
            PrKey::Key => {
                self.tx.exec(
                    &format!("UPDATE OR IGNORE {table} SET key = ?2 WHERE key = ?1"),
                    params![from, to],
                )?;
            }
            PrKey::Pr => {
                self.tx.exec(
                    &format!("UPDATE OR IGNORE {table} SET pr = ?2 WHERE pr = ?1"),
                    params![from, to],
                )?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "tests/fold.rs"]
mod tests;
