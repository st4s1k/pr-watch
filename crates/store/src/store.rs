use crate::authorizer::{Authorizer, Role};
use crate::statements::Statements;
use crate::stepguard::StepGuard;
use crate::stepshelf::StepShelf;
#[cfg(any(test, feature = "mocks"))]
use crate::template::Template;
pub use crate::tx::{AsRx, Rx, Tx};
use crate::tx::{NestedTx, TxInner};
use crate::StoreError;
use prw_types::failure::Failure;
use prw_types::statedir::StateDir;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::OnceLock;
use std::time::Duration;

use rusqlite::config::DbConfig;
pub use rusqlite::types::Type as SqlType;
pub use rusqlite::{
    params, Error as SqlError, OptionalExtension, Params, Result as SqlResult, Row,
};
use rusqlite::{Connection, OpenFlags, Transaction, TransactionBehavior};

static PROCESS_ROLE: OnceLock<Role> = OnceLock::new();
static NEXT_DB_ID: AtomicU64 = AtomicU64::new(1);

#[cfg(test)]
thread_local!(pub(crate) static MIGRATIONS: Cell<usize> = const { Cell::new(0) });

#[cfg(test)]
thread_local!(pub(crate) static DIR_HARDENINGS: Cell<usize> = const { Cell::new(0) });

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WriteStamp {
    pub data_version: i64,
    pub global_gen: u64,
    pub key_gen: u64,
}

#[derive(Default)]
struct WriteClock {
    accounted_changes: u64,
    global_gen: u64,
    by_key: HashMap<String, u64>,
}

pub struct Db {
    id: u64,
    conn: Connection,
    locks: Cell<u64>,
    step_depth: Cell<usize>,
    step_open: Cell<bool>,
    read_depth: Cell<usize>,
    write_depth: Cell<usize>,
    writes: RefCell<WriteClock>,
    shelf: RefCell<StepShelf>,
}

struct ReadGuard<'a>(&'a Db);

impl<'a> ReadGuard<'a> {
    fn enter(db: &'a Db) -> Self {
        db.read_depth.set(db.read_depth.get() + 1);
        ReadGuard(db)
    }
}

impl Drop for ReadGuard<'_> {
    fn drop(&mut self) {
        self.0
            .read_depth
            .set(self.0.read_depth.get().saturating_sub(1));
    }
}

impl AsRx for Db {
    fn as_rx(&self) -> Rx<'_> {
        self.rx()
    }
}

impl Db {
    fn begin_step_read(&self) -> SqlResult<()> {
        self.conn.execute_batch("BEGIN DEFERRED")?;
        self.step_open.set(true);
        self.took_lock();
        Ok(())
    }

    fn rollback(&self) {
        if let Err(why) = self.conn.execute_batch("ROLLBACK") {
            tracing::warn!(%why, "could not roll back sqlite transaction");
        }
    }

    fn commit_step_read(&self) -> SqlResult<()> {
        self.step_open.set(false);
        self.shelf.borrow_mut().drop_rows();
        if !self.conn.is_autocommit() {
            if let Err(err) = self.conn.execute_batch("COMMIT") {
                self.rollback();
                return Err(err);
            }
        }
        Ok(())
    }

    pub(crate) fn enter_read_step(&self) {
        self.step_depth.set(self.step_depth.get() + 1);
    }

    pub(crate) fn leave_read_step(&self, commit: bool) {
        let depth = self.step_depth.get().saturating_sub(1);
        self.step_depth.set(depth);
        if depth > 0 {
            return;
        }
        self.shelf.borrow_mut().end_step();
        if self.step_open.get() {
            self.step_open.set(false);
            if !self.conn.is_autocommit() {
                let sql = if commit { "COMMIT" } else { "ROLLBACK" };
                if self.conn.execute_batch(sql).is_err() && commit {
                    self.rollback();
                }
            }
        }
    }

    pub fn end_read(&self) {
        if self.read_depth.get() == 0 && self.step_open.get() {
            if let Err(why) = self.commit_step_read() {
                tracing::warn!(%why, "could not commit sqlite read step");
            }
        }
    }

    pub fn read_step<T>(&self, work: impl FnOnce() -> T) -> T {
        let mut guard = StepGuard::enter(self);
        let out = work();
        guard.finished = true;
        out
    }

    pub fn read_step_in<C, T>(
        ctx: &mut C,
        db: impl Fn(&C) -> &Db,
        work: impl FnOnce(&mut C) -> T,
    ) -> T {
        db(ctx).enter_read_step();
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| work(ctx)));
        match result {
            Ok(out) => {
                db(ctx).leave_read_step(true);
                out
            }
            Err(payload) => {
                db(ctx).leave_read_step(false);
                std::panic::resume_unwind(payload);
            }
        }
    }

    fn enter_write_step(&self) -> SqlResult<bool> {
        let depth = self.write_depth.get();
        if depth == 0 {
            if self.read_depth.get() == 0 && self.step_open.get() {
                self.commit_step_read()?;
            }
            self.conn.execute_batch("BEGIN IMMEDIATE")?;
            self.took_lock();
        }
        self.write_depth.set(depth + 1);
        Ok(depth == 0)
    }

    fn leave_write_step(&self, outer: bool, commit: bool) -> SqlResult<()> {
        self.write_depth
            .set(self.write_depth.get().saturating_sub(1));
        if outer && !self.conn.is_autocommit() {
            if commit {
                if let Err(err) = self.conn.execute_batch("COMMIT") {
                    self.rollback();
                    return Err(err);
                }
            } else {
                self.rollback();
            }
        }
        Ok(())
    }

    pub fn write_step_in<C, T, E: From<SqlError>>(
        ctx: &mut C,
        db: impl Fn(&C) -> &Db,
        work: impl FnOnce(&mut C) -> Result<T, E>,
    ) -> Result<T, E> {
        let outer = db(ctx).enter_write_step()?;
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| work(ctx)));
        match result {
            Ok(Ok(out)) => {
                db(ctx).leave_write_step(outer, true)?;
                Ok(out)
            }
            Ok(Err(err)) => {
                if let Err(why) = db(ctx).leave_write_step(outer, false) {
                    tracing::warn!(%why, "could not roll back sqlite write step after error");
                }
                Err(err)
            }
            Err(payload) => {
                if let Err(why) = db(ctx).leave_write_step(outer, false) {
                    tracing::warn!(%why, "could not roll back sqlite write step after panic");
                }
                std::panic::resume_unwind(payload);
            }
        }
    }

    pub fn write<T, E: From<SqlError>>(
        &self,
        work: impl FnOnce(&Tx<'_>) -> Result<T, E>,
    ) -> Result<T, E> {
        let inner = if self.write_depth.get() > 0 {
            TxInner::Nested(NestedTx::open(&self.conn, self.write_depth.get())?)
        } else {
            if self.read_depth.get() == 0 && self.step_open.get() {
                self.commit_step_read()?;
            }
            let tx = Transaction::new_unchecked(&self.conn, TransactionBehavior::Immediate)?;
            self.took_lock();
            TxInner::Tx(tx)
        };
        let tx = Tx::new(
            self.id,
            inner,
            &self.locks,
            &self.step_depth,
            &self.step_open,
        );
        let done = work(&tx)?;
        tx.commit()?;
        Ok(done)
    }

    pub fn read<T, E: From<SqlError>>(
        &self,
        work: impl FnOnce(&Rx<'_>) -> Result<T, E>,
    ) -> Result<T, E> {
        if !self.conn.is_autocommit() {
            let _guard = ReadGuard::enter(self);
            return work(&self.rx());
        }
        if self.step_depth.get() > 0 {
            self.begin_step_read()?;
            let _guard = ReadGuard::enter(self);
            return work(&self.rx());
        }
        let scope = Transaction::new_unchecked(&self.conn, TransactionBehavior::Deferred)?;
        self.took_lock();
        let _guard = ReadGuard::enter(self);
        let done = work(&self.rx())?;
        scope.commit()?;
        Ok(done)
    }

    pub fn rx(&self) -> Rx<'_> {
        Rx::new(
            self.id,
            &self.conn,
            &self.locks,
            &self.step_depth,
            &self.step_open,
        )
        .with_shelf(&self.shelf)
    }

    pub fn path(&self) -> Option<&str> {
        self.conn.path()
    }

    pub fn is_idle(&self) -> bool {
        self.conn.is_autocommit()
            && self.step_depth.get() == 0
            && !self.step_open.get()
            && self.read_depth.get() == 0
            && self.write_depth.get() == 0
    }

    fn sync_writes(&self, clock: &mut WriteClock) {
        let total = self.conn.total_changes();
        if total != clock.accounted_changes {
            clock.accounted_changes = total;
            clock.global_gen += 1;
        }
    }

    pub fn write_stamp(&self, key: &str) -> SqlResult<WriteStamp> {
        let (global_gen, key_gen) = {
            let mut clock = self.writes.borrow_mut();
            self.sync_writes(&mut clock);
            (
                clock.global_gen,
                clock.by_key.get(key).copied().unwrap_or(0),
            )
        };
        let data_version = self.rx().data_version()?;
        Ok(WriteStamp {
            data_version,
            global_gen,
            key_gen,
        })
    }

    pub(crate) fn write_tracked<T, E: From<SqlError>>(
        &self,
        key: Option<&str>,
        work: impl FnOnce(&Tx<'_>) -> Result<T, E>,
    ) -> Result<T, E> {
        {
            let mut clock = self.writes.borrow_mut();
            self.sync_writes(&mut clock);
        }
        let out = self.write(work);
        if out.is_ok() {
            let mut clock = self.writes.borrow_mut();
            let total = self.conn.total_changes();
            if total != clock.accounted_changes {
                clock.accounted_changes = total;
                if let Some(key) = key {
                    *clock.by_key.entry(key.to_string()).or_insert(0) += 1;
                }
            }
        }
        out
    }

    fn took_lock(&self) {
        self.locks.set(self.locks.get() + 1);
    }

    #[cfg(any(test, feature = "mocks"))]
    pub fn read_locks(&self) -> u64 {
        self.locks.get()
    }

    #[cfg(test)]
    pub(crate) fn raw(&self) -> &Connection {
        &self.conn
    }

    #[cfg(test)]
    pub(crate) fn raw_mut(&mut self) -> &mut Connection {
        &mut self.conn
    }

    #[cfg(test)]
    pub(crate) fn empty_in_memory() -> Db {
        Db::from(Connection::open_in_memory().expect("an in-memory db"))
    }
}

const STATEMENT_CACHE_CAPACITY: usize = 64;

impl From<Connection> for Db {
    fn from(mut conn: Connection) -> Db {
        conn.set_prepared_statement_cache_capacity(STATEMENT_CACHE_CAPACITY);
        Statements::counted(&mut conn);
        let accounted_changes = conn.total_changes();
        Db {
            id: NEXT_DB_ID.fetch_add(1, Ordering::Relaxed),
            conn,
            locks: Cell::new(0),
            step_depth: Cell::new(0),
            step_open: Cell::new(false),
            read_depth: Cell::new(0),
            write_depth: Cell::new(0),
            writes: RefCell::new(WriteClock {
                accounted_changes,
                global_gen: 0,
                by_key: HashMap::new(),
            }),
            shelf: RefCell::new(StepShelf::default()),
        }
    }
}

pub(crate) fn broken(why: rusqlite::Error) -> Failure {
    Failure::from(why)
}

pub(crate) const STEPS: [&str; 31] = ["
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
", "
CREATE TABLE asks (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    kind TEXT NOT NULL,
    body TEXT NOT NULL,
    at TEXT NOT NULL
);
CREATE TABLE ask_answers (
    id INTEGER PRIMARY KEY,
    ok INTEGER NOT NULL,
    body TEXT NOT NULL,
    at TEXT NOT NULL
);
", "
UPDATE states SET state = 'waits_for_approval' WHERE tbl = 'pr' AND state = 'waits_for_github';
", "
CREATE INDEX sessions_key ON sessions (key);
", "
UPDATE pr_links SET sprint = '' WHERE sprint = 'none';
", "
DELETE FROM serve WHERE name = 'history-found';
", "
WITH marks (kind) AS (VALUES ('short-done'), ('short-done-before'), ('short-comment')),
    looks (look) AS (VALUES ('conflict'), ('checks'))
UPDATE OR REPLACE serve
SET name = 'note:' || kind || ':' || substr(name, length('note:' || kind || ':' || look || '/') + 1) || '/' || look
FROM marks, looks
WHERE name GLOB 'note:' || kind || ':' || look || '/*[0-9]';
", "
CREATE TABLE slack_messages (channel TEXT NOT NULL, ts TEXT NOT NULL, thread TEXT NOT NULL, user TEXT NOT NULL, text TEXT NOT NULL, replies INTEGER NOT NULL, link TEXT NOT NULL, mention INTEGER NOT NULL, unread INTEGER NOT NULL, at INTEGER NOT NULL, PRIMARY KEY (channel, ts));
CREATE TABLE slack_cursors (channel TEXT PRIMARY KEY, name TEXT NOT NULL, kind TEXT NOT NULL, ts TEXT NOT NULL, read_at INTEGER NOT NULL);
CREATE TABLE slack_links (kind TEXT NOT NULL, target TEXT NOT NULL, channel TEXT NOT NULL, ts TEXT NOT NULL, thread TEXT NOT NULL, PRIMARY KEY (kind, target, channel, ts));
CREATE INDEX slack_links_target ON slack_links (kind, target);
", "
DROP INDEX IF EXISTS slack_links_target;
DROP TABLE IF EXISTS slack_links;
DROP TABLE IF EXISTS slack_cursors;
DROP TABLE IF EXISTS slack_messages;
"];

pub const SCHEMA: usize = STEPS.len();

pub struct Info {
    pub journal_mode: String,
    pub schema: u32,
    pub size: u64,
}

pub struct Store;

impl Store {
    pub fn set_process_role(role: Role) {
        if let Err(attempted) = PROCESS_ROLE.set(role) {
            tracing::debug!(?attempted, "process role already set");
        }
    }

    pub fn process_role() -> Option<Role> {
        PROCESS_ROLE.get().copied()
    }

    pub fn open_app(state_dir: &StateDir) -> Result<Db, StoreError> {
        open_app_at(&state_dir.db())
    }

    pub fn open_cli(state_dir: &StateDir, role: Role) -> Result<Db, StoreError> {
        open_cli_at(&state_dir.db(), role)
    }

    pub fn open_read(path: &Path) -> Result<Db, StoreError> {
        read(path)
    }

    fn schema(conn: &Connection) -> SqlResult<u32> {
        conn.query_row("PRAGMA user_version", [], |row| row.get(0))
    }

    fn migrate(conn: &mut Connection) -> SqlResult<()> {
        if Self::schema(conn)? as usize >= STEPS.len() {
            return Ok(());
        }
        #[cfg(test)]
        MIGRATIONS.with(|runs| runs.set(runs.get() + 1));
        let tx = Transaction::new_unchecked(conn, TransactionBehavior::Immediate)?;
        let done = Self::schema(&tx)? as usize;
        for (number, step) in STEPS.iter().enumerate().skip(done) {
            tx.execute_batch(step)?;
            tx.execute_batch(&format!("PRAGMA user_version = {}", number + 1))?;
        }
        tx.commit()
    }
}

pub fn open(path: &Path) -> Result<Db, StoreError> {
    match PROCESS_ROLE.get() {
        _ if path == Path::new(":memory:") => open_app_at(path),
        Some(Role::App) => open_app_at(path),
        Some(role) => open_cli_at(path, *role),
        None => open_unset_at(path),
    }
}

fn open_unset_at(path: &Path) -> Result<Db, StoreError> {
    let broken = |why| StoreError::NotOpened {
        path: path.to_path_buf(),
        why,
    };
    let mut conn = open_raw(path, true)?;
    match Store::schema(&conn).map_err(broken)? {
        0 => Store::migrate(&mut conn).map_err(broken)?,
        found if found as usize == SCHEMA => {}
        found => {
            return Err(StoreError::VersionMismatch {
                found,
                expected: u32::try_from(SCHEMA).unwrap_or(u32::MAX),
            })
        }
    }
    Authorizer::install(&mut conn, Role::App);
    Ok(Db::from(conn))
}

pub fn read(path: &Path) -> Result<Db, StoreError> {
    let broken = |why| StoreError::NotOpened {
        path: path.to_path_buf(),
        why,
    };
    let mut conn = open_raw(path, path == Path::new(":memory:"))?;
    conn.execute_batch("PRAGMA query_only = ON;")
        .map_err(broken)?;
    Authorizer::install(&mut conn, Role::App);
    Ok(Db::from(conn))
}

fn open_app_at(path: &Path) -> Result<Db, StoreError> {
    let broken = |why| StoreError::NotOpened {
        path: path.to_path_buf(),
        why,
    };
    let mut conn = open_raw(path, true)?;
    let schema = Store::schema(&conn).map_err(broken)? as usize;
    if schema > SCHEMA {
        return Err(StoreError::Newer {
            path: path.to_path_buf(),
            schema,
            known: SCHEMA,
        });
    }
    #[cfg(any(test, feature = "mocks"))]
    Template::lay(path, &mut conn, Store::migrate).map_err(broken)?;
    #[cfg(not(any(test, feature = "mocks")))]
    Store::migrate(&mut conn).map_err(broken)?;
    Authorizer::install(&mut conn, Role::App);
    Ok(Db::from(conn))
}

fn open_cli_at(path: &Path, role: Role) -> Result<Db, StoreError> {
    if path != Path::new(":memory:") {
        if let Err(why) = fs::symlink_metadata(path) {
            if why.kind() == std::io::ErrorKind::NotFound {
                return Err(StoreError::VersionMismatch {
                    found: 0,
                    expected: u32::try_from(SCHEMA).unwrap_or(u32::MAX),
                });
            }
        }
    }
    let broken = |why| StoreError::NotOpened {
        path: path.to_path_buf(),
        why,
    };
    let mut conn = open_raw(path, false)?;
    let found = Store::schema(&conn).map_err(broken)?;
    if found as usize != SCHEMA {
        return Err(StoreError::VersionMismatch {
            found,
            expected: u32::try_from(SCHEMA).unwrap_or(u32::MAX),
        });
    }
    Authorizer::install(&mut conn, role);
    Ok(Db::from(conn))
}

fn open_raw(path: &Path, create: bool) -> Result<Connection, StoreError> {
    let broken = |why| StoreError::NotOpened {
        path: path.to_path_buf(),
        why,
    };
    let conn = if path == Path::new(":memory:") {
        Connection::open_in_memory().map_err(broken)?
    } else {
        let target = real_path(path, create)?;
        let mut flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NOFOLLOW;
        if create {
            flags |= OpenFlags::SQLITE_OPEN_CREATE;
        }
        let conn = Connection::open_with_flags(&target, flags).map_err(broken)?;
        #[cfg(unix)]
        if create {
            set_private_file_mode(&target).map_err(|why| StoreError::NotMade {
                folder: target.clone(),
                why,
            })?;
        }
        conn
    };
    conn.set_db_config(DbConfig::SQLITE_DBCONFIG_DEFENSIVE, true)
        .map_err(broken)?;
    conn.busy_timeout(Duration::from_secs(5)).map_err(broken)?;
    let mode: String = conn
        .query_row("PRAGMA journal_mode", [], |row| row.get(0))
        .map_err(broken)?;
    if !mode.eq_ignore_ascii_case("wal") {
        conn.query_row("PRAGMA journal_mode = WAL", [], |_| Ok(()))
            .map_err(broken)?;
    }
    conn.execute_batch(
        "PRAGMA synchronous = NORMAL; PRAGMA foreign_keys = ON; PRAGMA trusted_schema = OFF; PRAGMA cell_size_check = ON;",
    )
    .map_err(broken)?;
    Ok(conn)
}

fn real_path(path: &Path, create: bool) -> Result<PathBuf, StoreError> {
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
    if create {
        create_private_dir(folder).map_err(not_made)?;
    } else if !folder.exists() {
        return Ok(path.to_path_buf());
    }
    Ok(prw_types::hostpath::HostPath::canonical(folder)
        .map_err(not_made)?
        .join(name))
}

pub(crate) fn set_private_file_mode(path: &Path) -> std::io::Result<()> {
    prw_types::safefile::SafeFile::set_private_file_mode(path)
}

pub(crate) fn create_private_dir(folder: &Path) -> std::io::Result<()> {
    let temp = prw_types::hostpath::HostPath::canonical_or(&std::env::temp_dir());
    #[cfg(test)]
    {
        let hardened =
            prw_types::safefile::SafeFile::create_private_dir_except(folder, Some(&temp))?;
        DIR_HARDENINGS.with(|runs| runs.set(runs.get() + hardened));
    }
    #[cfg(not(test))]
    prw_types::safefile::SafeFile::create_private_dir_except(folder, Some(&temp))?;
    Ok(())
}

impl Info {
    pub fn of(db: &Db, path: &Path) -> Result<Info, StoreError> {
        let broken = |why| StoreError::NotRead {
            path: path.to_path_buf(),
            why,
        };
        let rx = db.rx();
        Ok(Info {
            journal_mode: rx
                .query_row("PRAGMA journal_mode", [], |row| row.get(0))
                .map_err(broken)?,
            schema: rx
                .query_row("PRAGMA user_version", [], |row| row.get(0))
                .map_err(broken)?,
            size: fs::metadata(path).map_or(0, |meta| meta.len()),
        })
    }
}

#[cfg(test)]
#[path = "tests/store.rs"]
mod tests;
