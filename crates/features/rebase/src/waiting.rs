use prw_store::keep::Keep;
use prw_store::store::Db;
use prw_types::failure::{usage, Failure};
use prw_types::PrNumber;

pub(crate) struct Waiting<'a> {
    pub(crate) above: &'a str,
}

impl Waiting<'_> {
    pub(crate) const NOTE: &'static str = "rebase-waits";

    pub(crate) fn keys(conn: &Db) -> Result<Vec<String>, Failure> {
        let notes = Keep::on(conn).notes(Self::NOTE)?;
        Ok(notes.into_iter().map(|(key, _)| key).collect())
    }

    pub(crate) fn below(&self, conn: &Db) -> Result<Option<PrNumber>, Failure> {
        Keep::on(conn)
            .note_get(Self::NOTE, self.above)?
            .map(|number| number.parse().map_err(|why| usage(format!("{why}"))))
            .transpose()
    }

    pub(crate) fn begin(&self, conn: &Db, below: PrNumber) -> Result<bool, Failure> {
        let before = Keep::on(conn).note_claim(Self::NOTE, self.above, &below.to_string())?;
        Ok(before.is_some())
    }

    pub(crate) fn end(&self, conn: &Db) -> Result<(), Failure> {
        Keep::on(conn).note_del(Self::NOTE, self.above)
    }
}
