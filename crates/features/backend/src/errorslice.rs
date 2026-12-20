use prw_answers::errors::Summary;
use prw_answers::slices::ErrorsSlice;
use prw_store::store::Db;

const TOASTS: i64 = 15 * 60;

pub struct ErrorSlice<'a>(&'a Db);

impl<'a> ErrorSlice<'a> {
    pub fn of(conn: &'a Db) -> Self {
        Self(conn)
    }

    pub fn read(&self, now: i64) -> Option<ErrorsSlice> {
        let records = prw_errors::Record::list(self.0, true).ok()?;
        let (open, worst) = prw_errors::Record::summary(&records);
        let notices = prw_errors::Record::notices_typed(&records, now - TOASTS);
        Some(ErrorsSlice {
            errors: Summary {
                open,
                worst: worst.map(str::to_string),
            },
            notices,
        })
    }
}
