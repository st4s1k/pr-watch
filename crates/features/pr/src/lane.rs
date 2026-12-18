use std::cell::RefCell;

use prw_types::failure::Failure;

use crate::engine::Ctx;

pub trait CtxLane {
    fn read<T>(&self, job: impl FnOnce(&mut Ctx) -> T) -> Result<T, Failure>;

    #[track_caller]
    fn write<T: Send + 'static>(
        &self,
        job: impl FnOnce(&mut Ctx) -> T + Send + 'static,
    ) -> Result<T, Failure>;

    fn beside<T>(&self, job: impl FnOnce(&mut Ctx) -> T) -> Result<T, Failure>;
}

impl<L: CtxLane> CtxLane for &L {
    fn read<T>(&self, job: impl FnOnce(&mut Ctx) -> T) -> Result<T, Failure> {
        (**self).read(job)
    }

    #[track_caller]
    fn write<T: Send + 'static>(
        &self,
        job: impl FnOnce(&mut Ctx) -> T + Send + 'static,
    ) -> Result<T, Failure> {
        (**self).write(job)
    }

    fn beside<T>(&self, job: impl FnOnce(&mut Ctx) -> T) -> Result<T, Failure> {
        (**self).beside(job)
    }
}

pub struct DirectCtx<'c, 'a>(RefCell<&'c mut Ctx<'a>>);

impl<'c, 'a> DirectCtx<'c, 'a> {
    pub fn on(ctx: &'c mut Ctx<'a>) -> Self {
        Self(RefCell::new(ctx))
    }
}

impl CtxLane for DirectCtx<'_, '_> {
    fn read<T>(&self, job: impl FnOnce(&mut Ctx) -> T) -> Result<T, Failure> {
        Ok(job(&mut self.0.borrow_mut()))
    }

    fn write<T: Send + 'static>(
        &self,
        job: impl FnOnce(&mut Ctx) -> T + Send + 'static,
    ) -> Result<T, Failure> {
        self.read(job)
    }

    fn beside<T>(&self, job: impl FnOnce(&mut Ctx) -> T) -> Result<T, Failure> {
        self.read(job)
    }
}
