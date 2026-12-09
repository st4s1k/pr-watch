use crate::StoreError;
use prw_types::failure::Failure;
use prw_types::statedir::StateDir;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub use rusqlite::Connection;
use rusqlite::{OpenFlags, Transaction, TransactionBehavior};

pub(crate) fn broken(why: rusqlite::Error) -> Failure {
    Failure::from(why)
}

const STEPS: [&str; 23] = ["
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
", "
ALTER TABLE errors ADD COLUMN came_back_at INTEGER;
", "
ALTER TABLE sessions ADD COLUMN pass TEXT NOT NULL DEFAULT '';
", "
ALTER TABLE sessions ADD COLUMN cli TEXT NOT NULL DEFAULT 'claude';
ALTER TABLE sessions ADD COLUMN cli_why TEXT NOT NULL DEFAULT '';
ALTER TABLE sessions ADD COLUMN cli_model TEXT NOT NULL DEFAULT '';
ALTER TABLE sessions ADD COLUMN cli_effort TEXT NOT NULL DEFAULT '';
ALTER TABLE sessions ADD COLUMN continued_from TEXT NOT NULL DEFAULT '';
", "
CREATE TABLE pr_links (pr TEXT PRIMARY KEY, ticket TEXT NOT NULL, story TEXT NOT NULL, sprint TEXT NOT NULL);
", "
ALTER TABLE chats ADD COLUMN model TEXT NOT NULL DEFAULT '';
ALTER TABLE chats ADD COLUMN effort TEXT NOT NULL DEFAULT '';
ALTER TABLE chats ADD COLUMN restart INTEGER NOT NULL DEFAULT 0;
", "
DELETE FROM serve WHERE name IN ('history-unread', 'history-found');
", "
INSERT INTO states (tbl, key, state, version, since, \"by\", why)
SELECT 'say', r.key || '/reply/' || r.id,
    CASE WHEN r.status = 2 THEN 'posted'
        WHEN EXISTS (SELECT 1 FROM serve WHERE name = 'note:reply-unsure:' || r.key || '/' || r.thread) THEN 'unsure'
        WHEN r.status = 1 THEN 'due'
        ELSE 'written' END,
    1,
    CASE WHEN r.status = 2 THEN COALESCE((SELECT unixepoch(value) FROM serve
            WHERE name = 'note:reply-posted-at:' || r.key || '/' || r.thread), r.at)
        ELSE r.at END,
    'app', 'from the replies status'
FROM replies r;
DELETE FROM serve WHERE name LIKE 'note:reply-unsure:%' OR name LIKE 'note:reply-posted-at:%';
ALTER TABLE replies DROP COLUMN status;
INSERT INTO states (tbl, key, state, version, since, \"by\", why)
SELECT 'say', substr(name, 16) || '/note',
    CASE WHEN EXISTS (SELECT 1 FROM serve AS due WHERE due.name = 'note:push_note_due:' || substr(note.name, 16))
        THEN 'due' ELSE 'written' END,
    1, unixepoch(), 'app', 'from the push note rows'
FROM serve AS note WHERE name GLOB 'note:push_note:*';
DELETE FROM serve WHERE name GLOB 'note:push_note_due:*';
", "
ALTER TABLE sessions ADD COLUMN ended_why TEXT NOT NULL DEFAULT '';
"];

pub const SCHEMA: usize = STEPS.len();

pub struct Info {
    pub journal_mode: String,
    pub schema: u32,
    pub size: u64,
}

pub struct Store {
    path: PathBuf,
}

impl Store {
    pub fn of(state_dir: &StateDir) -> Store {
        Store {
            path: state_dir.db(),
        }
    }

    pub fn open(&self) -> Result<Connection, StoreError> {
        open(&self.path)
    }

    pub fn write<T, E: From<rusqlite::Error>>(
        conn: &mut Connection,
        work: impl FnOnce(&Transaction) -> Result<T, E>,
    ) -> Result<T, E> {
        Self::shared(conn, work)
    }

    pub(crate) fn shared<T, E: From<rusqlite::Error>>(
        conn: &Connection,
        work: impl FnOnce(&Transaction) -> Result<T, E>,
    ) -> Result<T, E> {
        let tx = Transaction::new_unchecked(conn, TransactionBehavior::Immediate)?;
        let schema = Self::schema(&tx)? as usize;
        if schema != SCHEMA && schema != 0 {
            let behind = StoreError::Behind {
                schema,
                known: SCHEMA,
            };
            return Err(rusqlite::Error::ToSqlConversionFailure(Box::new(behind)).into());
        }
        let done = work(&tx)?;
        tx.commit()?;
        Ok(done)
    }

    fn schema(conn: &Connection) -> rusqlite::Result<u32> {
        conn.query_row("PRAGMA user_version", [], |row| row.get(0))
    }

    fn migrate(conn: &mut Connection) -> rusqlite::Result<()> {
        if Self::schema(conn)? as usize >= STEPS.len() {
            return Ok(());
        }
        let tx = Transaction::new_unchecked(conn, TransactionBehavior::Immediate)?;
        let done = Self::schema(&tx)? as usize;
        for (number, step) in STEPS.iter().enumerate().skip(done) {
            tx.execute_batch(step)?;
            tx.execute_batch(&format!("PRAGMA user_version = {}", number + 1))?;
        }
        tx.commit()
    }
}

pub fn open(path: &Path) -> Result<Connection, StoreError> {
    open_as(path, false)
}

pub fn open_migrating(path: &Path) -> Result<Connection, StoreError> {
    open_as(path, true)
}

fn open_as(path: &Path, moves_older: bool) -> Result<Connection, StoreError> {
    let broken = |why| StoreError::NotOpened {
        path: path.to_path_buf(),
        why,
    };
    let flags = OpenFlags::default() | OpenFlags::SQLITE_OPEN_NOFOLLOW;
    let mut conn = Connection::open_with_flags(real_path(path)?, flags).map_err(broken)?;
    conn.busy_timeout(Duration::from_secs(5)).map_err(broken)?;
    conn.query_row("PRAGMA journal_mode = WAL", [], |_| Ok(()))
        .map_err(broken)?;
    conn.execute_batch(
        "PRAGMA synchronous = NORMAL; PRAGMA foreign_keys = ON; PRAGMA trusted_schema = OFF;",
    )
    .map_err(broken)?;
    let schema = Store::schema(&conn).map_err(broken)? as usize;
    if schema > SCHEMA {
        return Err(StoreError::Newer {
            path: path.to_path_buf(),
            schema,
            known: SCHEMA,
        });
    }
    if moves_older || schema == 0 {
        Store::migrate(&mut conn).map_err(broken)?;
    }
    Ok(conn)
}

pub fn read(path: &Path) -> Result<Connection, StoreError> {
    let conn = open(path)?;
    conn.execute_batch("PRAGMA query_only = ON;")
        .map_err(|why| StoreError::NotOpened {
            path: path.to_path_buf(),
            why,
        })?;
    Ok(conn)
}

fn real_path(path: &Path) -> Result<PathBuf, StoreError> {
    let (Some(folder), Some(name)) = (path.parent(), path.file_name()) else {
        return Ok(path.to_path_buf());
    };
    if folder.as_os_str().is_empty() {
        return Ok(path.to_path_buf());
    }
    let not_made = |why| StoreError::NotMade {
        folder: folder.to_path_buf(),
        why,
    };
    fs::create_dir_all(folder).map_err(not_made)?;
    Ok(fs::canonicalize(folder).map_err(not_made)?.join(name))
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

#[cfg(test)]
#[path = "tests/store.rs"]
mod tests;
