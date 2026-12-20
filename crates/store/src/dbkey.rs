use std::path::PathBuf;

use rusqlite::Connection;

#[derive(Clone, PartialEq, Eq, Hash)]
pub(crate) enum DbKey {
    File(PathBuf),
    Memory(u64),
}

impl DbKey {
    pub(crate) fn of(conn: &Connection, id: u64) -> Self {
        match conn.path() {
            Some(path) if !path.is_empty() => Self::File(PathBuf::from(path)),
            _ => Self::Memory(id),
        }
    }
}
