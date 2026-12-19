use std::cell::RefCell;

use prw_store::store::Db;
use prw_types::failure::Failure;

pub trait UsageLane {
    fn read<T>(&self, job: impl FnOnce(&Db) -> T) -> Result<T, Failure>;

    #[track_caller]
    fn write<T: Send + 'static>(
        &self,
        job: impl FnOnce(&mut Db) -> T + Send + 'static,
    ) -> Result<T, Failure>;
}

impl<L: UsageLane> UsageLane for &L {
    fn read<T>(&self, job: impl FnOnce(&Db) -> T) -> Result<T, Failure> {
        (**self).read(job)
    }

    #[track_caller]
    fn write<T: Send + 'static>(
        &self,
        job: impl FnOnce(&mut Db) -> T + Send + 'static,
    ) -> Result<T, Failure> {
        (**self).write(job)
    }
}

pub struct DirectDb<'a>(RefCell<&'a mut Db>);

impl<'a> DirectDb<'a> {
    pub fn on(conn: &'a mut Db) -> Self {
        Self(RefCell::new(conn))
    }
}

impl UsageLane for DirectDb<'_> {
    fn read<T>(&self, job: impl FnOnce(&Db) -> T) -> Result<T, Failure> {
        Ok(job(&self.0.borrow()))
    }

    fn write<T: Send + 'static>(
        &self,
        job: impl FnOnce(&mut Db) -> T + Send + 'static,
    ) -> Result<T, Failure> {
        Ok(job(&mut self.0.borrow_mut()))
    }
}
