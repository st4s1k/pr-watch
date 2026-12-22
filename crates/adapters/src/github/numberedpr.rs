use serde::Deserialize;

#[derive(Deserialize)]
pub(super) struct NumberedPr {
    pub(super) number: u64,
}
