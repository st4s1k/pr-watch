#[derive(Clone, Debug, PartialEq, thiserror::Error)]
#[error("could not keep what the session left uncommitted ({why}): its folder stays: {folder}")]
pub struct Unkept {
    pub why: String,
    pub folder: String,
}
