use prw_core::log::OrLog;
use prw_store::keep;
use prw_store::store::Db;

const NOTE: &str = "start-failed";

pub(crate) struct FailedStart<'a> {
    pub(crate) unit: &'a str,
}

impl FailedStart<'_> {
    pub(crate) fn at(&self, conn: &Db) -> Option<i64> {
        keep::Keep::on(conn)
            .note_get(NOTE, self.unit)
            .ok()
            .flatten()
            .and_then(|value| value.parse().ok())
    }

    pub(crate) fn keep(&self, conn: &mut Db, now: i64) {
        keep::Keep::on(conn)
            .note_put(NOTE, self.unit, &now.to_string())
            .or_log("keep failed start note");
    }

    pub(crate) fn clear(&self, conn: &mut Db) {
        keep::Keep::on(conn)
            .note_del(NOTE, self.unit)
            .or_log("clear failed start note");
    }
}
