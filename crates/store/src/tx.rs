use std::any::Any;
use std::cell::{Cell, RefCell};

use rusqlite::{Connection, OptionalExtension, Params, Result as SqlResult, Row, Transaction};

use crate::dbkey::DbKey;
use crate::stepshelf::StepShelf;

pub struct Rx<'a> {
    id: u64,
    conn: &'a Connection,
    locks: &'a Cell<u64>,
    step_depth: &'a Cell<usize>,
    step_open: &'a Cell<bool>,
    shelf: Option<&'a RefCell<StepShelf>>,
}

impl<'a> Rx<'a> {
    pub(crate) fn new(
        id: u64,
        conn: &'a Connection,
        locks: &'a Cell<u64>,
        step_depth: &'a Cell<usize>,
        step_open: &'a Cell<bool>,
    ) -> Self {
        Self {
            id,
            conn,
            locks,
            step_depth,
            step_open,
            shelf: None,
        }
    }

    pub(crate) fn with_shelf(self, shelf: &'a RefCell<StepShelf>) -> Self {
        Self {
            shelf: Some(shelf),
            ..self
        }
    }

    fn shelf(&self) -> Option<&'a RefCell<StepShelf>> {
        let shelf = self.shelf.filter(|_| self.step_depth.get() > 0)?;
        if self.conn.is_autocommit() {
            shelf.borrow_mut().drop_rows();
        }
        if !shelf.borrow().takes_rows() {
            return None;
        }
        self.locked();
        self.step_open.get().then_some(shelf)
    }

    pub fn shelved<M: Any + Send, T, E>(
        &self,
        slot: &str,
        load: impl FnOnce() -> Result<M, E>,
        pick: impl FnOnce(&M) -> T,
    ) -> Option<Result<T, E>> {
        let shelf = self.shelf()?;
        if !shelf.borrow().has(slot) {
            match load() {
                Ok(rows) => shelf.borrow_mut().put(slot, rows),
                Err(why) => return Some(Err(why)),
            }
        }
        let kept = shelf.borrow();
        kept.get::<M>(slot).map(|rows| Ok(pick(rows)))
    }

    pub(crate) fn cache_key(&self) -> DbKey {
        DbKey::of(self.conn, self.id)
    }

    fn locked(&self) -> &Connection {
        if self.conn.is_autocommit() {
            if self.step_depth.get() > 0 && self.conn.execute_batch("BEGIN DEFERRED").is_ok() {
                self.step_open.set(true);
            }
            self.locks.set(self.locks.get() + 1);
        }
        self.conn
    }

    pub fn query_row<T, P: Params, F: FnOnce(&Row<'_>) -> SqlResult<T>>(
        &self,
        sql: &str,
        params: P,
        f: F,
    ) -> SqlResult<T> {
        self.locked().prepare_cached(sql)?.query_row(params, f)
    }

    pub fn query_opt<T, P: Params, F: FnOnce(&Row<'_>) -> SqlResult<T>>(
        &self,
        sql: &str,
        params: P,
        f: F,
    ) -> SqlResult<Option<T>> {
        self.query_row(sql, params, f).optional()
    }

    pub fn query_map<T, P: Params, F: FnMut(&Row<'_>) -> SqlResult<T>>(
        &self,
        sql: &str,
        params: P,
        f: F,
    ) -> SqlResult<Vec<T>> {
        let mut statement = self.locked().prepare_cached(sql)?;
        let rows = statement.query_map(params, f)?;
        rows.collect()
    }

    pub fn data_version(&self) -> SqlResult<i64> {
        let read = || {
            self.locked()
                .query_row("PRAGMA data_version", [], |row| row.get(0))
        };
        self.shelved("data_version", read, |version: &i64| *version)
            .unwrap_or_else(read)
    }
}

pub trait AsRx {
    fn as_rx(&self) -> Rx<'_>;
}

impl AsRx for Rx<'_> {
    fn as_rx(&self) -> Rx<'_> {
        Rx {
            id: self.id,
            conn: self.conn,
            locks: self.locks,
            step_depth: self.step_depth,
            step_open: self.step_open,
            shelf: self.shelf,
        }
    }
}

pub(crate) struct NestedTx<'a> {
    conn: &'a Connection,
    name: String,
    committed: bool,
}

impl<'a> NestedTx<'a> {
    pub(crate) fn open(conn: &'a Connection, depth: usize) -> SqlResult<Self> {
        let name = format!("prw_w_{depth}");
        conn.execute_batch(&format!("SAVEPOINT {name}"))?;
        Ok(Self {
            conn,
            name,
            committed: false,
        })
    }

    fn commit(mut self) -> SqlResult<()> {
        self.committed = true;
        self.conn.execute_batch(&format!("RELEASE {}", self.name))
    }
}

impl Drop for NestedTx<'_> {
    fn drop(&mut self) {
        if !self.committed {
            if let Err(why) = self
                .conn
                .execute_batch(&format!("ROLLBACK TO {}; RELEASE {}", self.name, self.name))
            {
                tracing::warn!(savepoint = %self.name, %why, "could not roll back nested sqlite savepoint");
            }
        }
    }
}

pub(crate) enum TxInner<'a> {
    Tx(Transaction<'a>),
    Nested(NestedTx<'a>),
}

impl TxInner<'_> {
    fn conn(&self) -> &Connection {
        match self {
            TxInner::Tx(tx) => tx,
            TxInner::Nested(nested) => nested.conn,
        }
    }

    pub(crate) fn commit(self) -> SqlResult<()> {
        match self {
            TxInner::Tx(tx) => tx.commit(),
            TxInner::Nested(nested) => nested.commit(),
        }
    }
}

pub struct Tx<'a> {
    id: u64,
    inner: TxInner<'a>,
    locks: &'a Cell<u64>,
    step_depth: &'a Cell<usize>,
    step_open: &'a Cell<bool>,
}

impl<'a> Tx<'a> {
    pub(crate) fn new(
        id: u64,
        inner: TxInner<'a>,
        locks: &'a Cell<u64>,
        step_depth: &'a Cell<usize>,
        step_open: &'a Cell<bool>,
    ) -> Self {
        Self {
            id,
            inner,
            locks,
            step_depth,
            step_open,
        }
    }

    pub(crate) fn commit(self) -> SqlResult<()> {
        self.inner.commit()
    }

    pub fn exec<P: Params>(&self, sql: &str, params: P) -> SqlResult<usize> {
        self.inner.conn().execute(sql, params)
    }

    pub fn last_insert_rowid(&self) -> i64 {
        self.inner.conn().last_insert_rowid()
    }

    pub fn rx(&self) -> Rx<'_> {
        Rx::new(
            self.id,
            self.inner.conn(),
            self.locks,
            self.step_depth,
            self.step_open,
        )
    }

    pub fn query_row<T, P: Params, F: FnOnce(&Row<'_>) -> SqlResult<T>>(
        &self,
        sql: &str,
        params: P,
        f: F,
    ) -> SqlResult<T> {
        self.inner.conn().prepare_cached(sql)?.query_row(params, f)
    }

    pub fn query_opt<T, P: Params, F: FnOnce(&Row<'_>) -> SqlResult<T>>(
        &self,
        sql: &str,
        params: P,
        f: F,
    ) -> SqlResult<Option<T>> {
        self.query_row(sql, params, f).optional()
    }

    pub fn query_map<T, P: Params, F: FnMut(&Row<'_>) -> SqlResult<T>>(
        &self,
        sql: &str,
        params: P,
        f: F,
    ) -> SqlResult<Vec<T>> {
        self.rx().query_map(sql, params, f)
    }
}

impl AsRx for Tx<'_> {
    fn as_rx(&self) -> Rx<'_> {
        self.rx()
    }
}
