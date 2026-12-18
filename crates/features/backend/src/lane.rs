use prw_sessions::lane::Lane;
use prw_store::store::Db;

use crate::runtime::AppRuntime;

pub(crate) struct RuntimeLane<'a>(pub(crate) &'a AppRuntime);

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
            .write_blocking_quiet(job)
            .map_err(|why| prw_sessions::Error::Stored(why.to_string()))
    }
}
