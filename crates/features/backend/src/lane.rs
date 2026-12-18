use prw_sessions::lane::Lane;
use prw_store::store::Db;
use prw_store::DbChange;

use crate::runtime::AppRuntime;

pub(crate) struct RuntimeLane<'a>(pub(crate) &'a AppRuntime);

pub(crate) struct LaneJob<F>(pub(crate) F);

impl<T, F> DbChange for LaneJob<F>
where
    T: Send + 'static,
    F: FnOnce(&mut Db) -> T + Send + 'static,
{
    type Answer = T;

    fn apply(self, db: &mut Db) -> T {
        (self.0)(db)
    }
}

impl Lane for RuntimeLane<'_> {
    fn read<T>(&self, job: impl FnOnce(&Db) -> T) -> Result<T, prw_sessions::Error> {
        let conn = self
            .0
            .reader()
            .map_err(|why| prw_sessions::Error::Stored(why.to_string()))?;
        Ok(job(&conn))
    }

    #[track_caller]
    fn write<T: Send + 'static>(
        &self,
        job: impl FnOnce(&mut Db) -> T + Send + 'static,
    ) -> Result<T, prw_sessions::Error> {
        self.0
            .write_blocking_quiet(LaneJob(job))
            .map_err(|why| prw_sessions::Error::Stored(why.to_string()))
    }
}
