use prw_store::store::{Rx, SqlError};

pub(crate) struct KeptDraft {
    pub chat: String,
    pub data: String,
}

impl KeptDraft {
    pub(crate) fn all(rx: &Rx<'_>) -> Result<Vec<Self>, SqlError> {
        rx.query_map("SELECT chat, data FROM drafts", [], |row| {
            Ok(Self {
                chat: row.get(0)?,
                data: row.get(1)?,
            })
        })
    }
}
