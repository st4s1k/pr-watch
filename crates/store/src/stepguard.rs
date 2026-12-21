use crate::store::Db;

pub(crate) struct StepGuard<'a> {
    db: &'a Db,
    pub(crate) finished: bool,
}

impl<'a> StepGuard<'a> {
    pub(crate) fn enter(db: &'a Db) -> Self {
        db.enter_read_step();
        db.shelf().borrow_mut().enter();
        StepGuard {
            db,
            finished: false,
        }
    }
}

impl Drop for StepGuard<'_> {
    fn drop(&mut self) {
        self.db.leave_read_step(self.finished);
        self.db.shelf().borrow_mut().leave();
    }
}
