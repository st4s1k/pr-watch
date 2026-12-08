use prw_store::store::{self, Connection};
use std::path::Path;

pub struct DataVersion(Connection);

impl DataVersion {
    pub fn open(path: &Path) -> Option<Self> {
        store::read(path).ok().map(Self)
    }

    pub fn now(&self) -> i64 {
        self.0
            .query_row("PRAGMA data_version", [], |row| row.get(0))
            .unwrap_or(0)
    }
}
