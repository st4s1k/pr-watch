//! `pr-watch.db`: only prw opens it. WAL, a busy timeout of 5 s, the schema's version in SQLite's own
//! `PRAGMA user_version`, one numbered step per change. Every write is one `BEGIN IMMEDIATE` transaction.
use crate::statedir::StateDir;
use crate::wire::{usage, Failure};
use crate::StoreError;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub use rusqlite::Connection;
use rusqlite::TransactionBehavior;

pub(crate) fn broken(why: rusqlite::Error) -> Failure {
    usage(format!("pr-watch.db: {why}"))
}

/// The steps of the schema: step N takes the db from version N-1 to N.
const STEPS: [&str; 15] = ["
CREATE TABLE states (
    tbl TEXT NOT NULL, key TEXT NOT NULL, state TEXT NOT NULL, version INTEGER NOT NULL, since INTEGER NOT NULL,
    \"by\" TEXT NOT NULL, why TEXT NOT NULL, owner_job TEXT NOT NULL DEFAULT '', parked INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (tbl, key));
CREATE TABLE moves (
    id INTEGER PRIMARY KEY, tbl TEXT NOT NULL, key TEXT NOT NULL, event TEXT NOT NULL, frm TEXT NOT NULL,
    \"to\" TEXT NOT NULL, \"by\" TEXT NOT NULL, at INTEGER NOT NULL, why TEXT NOT NULL, version INTEGER NOT NULL,
    refused INTEGER NOT NULL DEFAULT 0);
CREATE INDEX moves_at ON moves (at);
CREATE INDEX moves_key ON moves (tbl, key);
CREATE TABLE pictures (tbl TEXT NOT NULL, key TEXT NOT NULL, at INTEGER NOT NULL, facts TEXT NOT NULL,
    PRIMARY KEY (tbl, key));
", "
CREATE TABLE items (pr TEXT NOT NULL, item TEXT NOT NULL, kind TEXT NOT NULL, PRIMARY KEY (pr, item));
CREATE TABLE names (login TEXT PRIMARY KEY, name TEXT NOT NULL, at INTEGER NOT NULL);
CREATE TABLE dones (key TEXT NOT NULL, job TEXT NOT NULL, outcome TEXT NOT NULL, at INTEGER NOT NULL,
    taken INTEGER NOT NULL DEFAULT 0, PRIMARY KEY (key, job));
CREATE TABLE changes (key TEXT PRIMARY KEY, why TEXT NOT NULL, at INTEGER NOT NULL);
", "
CREATE TABLE serve (name TEXT PRIMARY KEY, value TEXT NOT NULL);
", "
CREATE TABLE sessions (
    id TEXT PRIMARY KEY, kind TEXT NOT NULL, key TEXT NOT NULL, pr TEXT NOT NULL, job TEXT NOT NULL,
    host TEXT NOT NULL, claude TEXT NOT NULL, since INTEGER NOT NULL, state TEXT NOT NULL);
CREATE INDEX sessions_pr ON sessions (pr);
", "
ALTER TABLE sessions ADD COLUMN folder TEXT NOT NULL DEFAULT '';
ALTER TABLE sessions ADD COLUMN began INTEGER NOT NULL DEFAULT 0;
ALTER TABLE sessions ADD COLUMN event TEXT NOT NULL DEFAULT '';
ALTER TABLE sessions ADD COLUMN event_at INTEGER NOT NULL DEFAULT 0;
ALTER TABLE sessions ADD COLUMN now TEXT NOT NULL DEFAULT '';
ALTER TABLE sessions ADD COLUMN tool TEXT NOT NULL DEFAULT '';
ALTER TABLE sessions ADD COLUMN tool_at INTEGER NOT NULL DEFAULT 0;
ALTER TABLE sessions ADD COLUMN restarted INTEGER NOT NULL DEFAULT 0;
", "
CREATE TABLE staged (key TEXT PRIMARY KEY, folder TEXT NOT NULL, head TEXT NOT NULL, at INTEGER NOT NULL);
CREATE TABLE replies (id INTEGER PRIMARY KEY, key TEXT NOT NULL, thread TEXT NOT NULL, body TEXT NOT NULL,
    at INTEGER NOT NULL, status INTEGER NOT NULL DEFAULT 0);
CREATE TABLE switches (key TEXT NOT NULL, name TEXT NOT NULL, value INTEGER NOT NULL, PRIMARY KEY (key, name));
", "
CREATE TABLE errors (
    id TEXT PRIMARY KEY, key TEXT NOT NULL UNIQUE, source TEXT NOT NULL, severity TEXT NOT NULL, message TEXT NOT NULL,
    detail TEXT, fix_hint TEXT, link TEXT, repo TEXT, pr INTEGER, reporter TEXT NOT NULL, count INTEGER NOT NULL,
    first_seen INTEGER NOT NULL, last_seen INTEGER NOT NULL, recovered_at INTEGER, acknowledged_at INTEGER,
    back INTEGER NOT NULL DEFAULT 0, notice TEXT, notice_at INTEGER, failing_since INTEGER);
CREATE TABLE error_history (
    id INTEGER PRIMARY KEY, at INTEGER NOT NULL, error_id TEXT NOT NULL, source TEXT NOT NULL, severity TEXT NOT NULL,
    repo TEXT, message TEXT NOT NULL, detail TEXT);
", "
CREATE TABLE chats (
    id TEXT PRIMARY KEY, spec TEXT NOT NULL, args TEXT NOT NULL, session TEXT NOT NULL DEFAULT '', state TEXT NOT NULL,
    hold TEXT NOT NULL DEFAULT '', at INTEGER NOT NULL, last INTEGER NOT NULL, seen INTEGER NOT NULL DEFAULT 0);
CREATE TABLE chat_messages (
    chat TEXT NOT NULL, n INTEGER NOT NULL, at INTEGER NOT NULL, who TEXT NOT NULL, kind TEXT NOT NULL,
    text TEXT NOT NULL, fields TEXT NOT NULL, PRIMARY KEY (chat, n));
CREATE TABLE chat_asks (
    chat TEXT NOT NULL, session TEXT NOT NULL, n INTEGER NOT NULL, at INTEGER NOT NULL, text TEXT NOT NULL,
    state TEXT NOT NULL, PRIMARY KEY (chat, session, n));
CREATE TABLE drafts (chat TEXT PRIMARY KEY, data TEXT NOT NULL);
CREATE TABLE ticket_asks (id TEXT PRIMARY KEY, data TEXT NOT NULL);
", "
CREATE TABLE memory (key TEXT PRIMARY KEY, value TEXT NOT NULL, at INTEGER NOT NULL);
", "
ALTER TABLE sessions ADD COLUMN doing TEXT NOT NULL DEFAULT '';
ALTER TABLE sessions ADD COLUMN waits TEXT NOT NULL DEFAULT '';
ALTER TABLE sessions ADD COLUMN waits_on TEXT NOT NULL DEFAULT '';
ALTER TABLE sessions ADD COLUMN line_at INTEGER NOT NULL DEFAULT 0;
", "
ALTER TABLE errors ADD COLUMN version TEXT;
", "
ALTER TABLE states ADD COLUMN parked_at INTEGER NOT NULL DEFAULT 0;
", "
ALTER TABLE staged ADD COLUMN read TEXT NOT NULL DEFAULT '';
", "
DELETE FROM serve WHERE name LIKE 'note:reviewgoon:%' OR name LIKE 'note:ticketgoon:%';
", "
ALTER TABLE sessions ADD COLUMN first_prompt TEXT NOT NULL DEFAULT '';
"];

/// The schema version this build expects: the number of steps.
pub const SCHEMA: u32 = STEPS.len() as u32;

/// What `prw db` says about the file.
pub struct Info {
    pub journal_mode: String,
    pub schema: u32,
    pub size: u64,
}

/// The database of one state folder. The app owns it and opens it for each job.
pub struct Store {
    path: PathBuf,
}

impl Store {
    pub fn of(state_dir: &StateDir) -> Store {
        Store {
            path: state_dir.db(),
        }
    }

    /// A connection to it, opened as `open` does.
    pub fn open(&self) -> Result<Connection, StoreError> {
        open(&self.path)
    }

    /// A write: a transaction that takes the write lock at once, so two processes never read, then both write.
    pub fn write(conn: &mut Connection) -> rusqlite::Result<rusqlite::Transaction<'_>> {
        conn.transaction_with_behavior(TransactionBehavior::Immediate)
    }

    fn schema(conn: &Connection) -> rusqlite::Result<u32> {
        conn.query_row("PRAGMA user_version", [], |row| row.get(0))
    }

    fn migrate(conn: &mut Connection) -> rusqlite::Result<()> {
        if Self::schema(conn)? as usize >= STEPS.len() {
            return Ok(());
        }
        let tx = Self::write(conn)?;
        let done = Self::schema(&tx)? as usize;
        for (number, step) in STEPS.iter().enumerate().skip(done) {
            tx.execute_batch(step)?;
            tx.execute_batch(&format!("PRAGMA user_version = {}", number + 1))?;
        }
        tx.commit()
    }
}

/// The db at `path` (its folder made), in WAL and migrated to the latest step.
pub fn open(path: &Path) -> Result<Connection, StoreError> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder).map_err(|why| StoreError::NotMade {
            folder: folder.to_path_buf(),
            why,
        })?;
    }
    let broken = |why| StoreError::NotOpened {
        path: path.to_path_buf(),
        why,
    };
    let mut conn = Connection::open(path).map_err(broken)?;
    conn.busy_timeout(Duration::from_secs(5)).map_err(broken)?;
    conn.query_row("PRAGMA journal_mode = WAL", [], |_| Ok(()))
        .map_err(broken)?;
    Store::migrate(&mut conn).map_err(broken)?;
    Ok(conn)
}

impl Info {
    pub fn of(conn: &Connection, path: &Path) -> Result<Info, StoreError> {
        let broken = |why| StoreError::NotRead {
            path: path.to_path_buf(),
            why,
        };
        Ok(Info {
            journal_mode: conn
                .query_row("PRAGMA journal_mode", [], |row| row.get(0))
                .map_err(broken)?,
            schema: Store::schema(conn).map_err(broken)?,
            size: fs::metadata(path).map_or(0, |meta| meta.len()),
        })
    }
}
