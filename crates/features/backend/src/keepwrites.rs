use prw_store::keep::Keep;
use prw_store::store::Db;
use prw_store::DbChange;
use prw_types::failure::Failure;

pub(crate) struct ServePut {
    pub name: &'static str,
    pub value: String,
}

impl DbChange for ServePut {
    type Answer = Result<(), Failure>;

    fn apply(self, db: &mut Db) -> Self::Answer {
        Keep::on(db).serve_put(self.name, &self.value)
    }
}

pub(crate) struct MigrationDismissed;

impl DbChange for MigrationDismissed {
    type Answer = Result<(), Failure>;

    fn apply(self, db: &mut Db) -> Self::Answer {
        prw_updates::Migration::dismiss(db)
    }
}
