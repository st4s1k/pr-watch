use std::cell::RefCell;

use prw_store::store::Db;

use crate::Error;

pub trait Lane {
    fn read<T>(&self, job: impl FnOnce(&Db) -> T) -> Result<T, Error>;

    #[track_caller]
    fn write<T: Send + 'static>(
        &self,
        job: impl FnOnce(&mut Db) -> T + Send + 'static,
    ) -> Result<T, Error>;
}

impl<L: Lane> Lane for &L {
    fn read<T>(&self, job: impl FnOnce(&Db) -> T) -> Result<T, Error> {
        (**self).read(job)
    }

    #[track_caller]
    fn write<T: Send + 'static>(
        &self,
        job: impl FnOnce(&mut Db) -> T + Send + 'static,
    ) -> Result<T, Error> {
        (**self).write(job)
    }
}

pub struct Direct<'a>(RefCell<&'a mut Db>);

impl<'a> Direct<'a> {
    pub fn on(conn: &'a mut Db) -> Self {
        Self(RefCell::new(conn))
    }
}

impl Lane for Direct<'_> {
    fn read<T>(&self, job: impl FnOnce(&Db) -> T) -> Result<T, Error> {
        Ok(job(&self.0.borrow()))
    }

    fn write<T: Send + 'static>(
        &self,
        job: impl FnOnce(&mut Db) -> T + Send + 'static,
    ) -> Result<T, Error> {
        Ok(job(&mut self.0.borrow_mut()))
    }
}
