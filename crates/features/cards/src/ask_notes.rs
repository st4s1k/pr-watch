use prw_pr::engine::REBASED_SAME;
use prw_store::keep;
use prw_store::store::Connection;
use prw_types::failure::Failure;

#[derive(Default)]
pub struct AskNotes {
    pub same_heads: String,
}

impl AskNotes {
    pub(crate) fn of(conn: &Connection, key: &str, head: &str) -> Result<Self, Failure> {
        Ok(Self {
            same_heads: keep::Keep::on(conn)
                .note_get(REBASED_SAME, &format!("{key}/{head}"))?
                .unwrap_or_default(),
        })
    }
}
