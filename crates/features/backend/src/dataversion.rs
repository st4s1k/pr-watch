use prw_store::store::{self, Db};
use prw_store::StoreError;
use std::path::Path;

pub struct DataVersion(Db);

impl DataVersion {
    pub fn open(path: &Path) -> Result<Self, StoreError> {
        store::read(path).map(Self)
    }

    pub fn now(&self) -> i64 {
        self.0.rx().data_version().unwrap_or(0)
    }
}
