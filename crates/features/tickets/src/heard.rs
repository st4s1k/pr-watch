use crate::Error;

#[must_use]
pub enum Heard {
    Typed(String),
    Waits(String),
}

impl Heard {
    pub fn typed(self) -> Result<String, Error> {
        match self {
            Heard::Typed(id) => Ok(id),
            Heard::Waits(id) => Err(Error::Waits(id)),
        }
    }
}
