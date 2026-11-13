//! SQLite's `data_version` of one connection: it changes when another connection wrote.
use prw_core::store::{self, Connection};
use std::path::Path;

pub struct DataVersion(Connection);

impl DataVersion {
    /// A connection to the db at `path`; none when it cannot be opened.
    pub fn open(path: &Path) -> Option<Self> {
        store::open(path).ok().map(Self)
    }

    pub fn now(&self) -> i64 {
        self.0
            .query_row("PRAGMA data_version", [], |row| row.get(0))
            .unwrap_or(0)
    }
}
