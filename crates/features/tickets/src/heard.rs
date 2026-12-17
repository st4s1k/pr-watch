use prw_sessions::wait::Wait;

use crate::Error;

#[must_use]
pub enum Heard {
    Typed(String),
    Waits(String, Wait),
}

impl Heard {
    pub fn typed(self) -> Result<String, Error> {
        match self {
            Heard::Typed(id) => Ok(id),
            Heard::Waits(id, wait) => Err(Error::Waits(id, wait)),
        }
    }
}
