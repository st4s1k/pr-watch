use std::fmt;

use crate::HostError;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Why(pub String);

impl fmt::Display for Why {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(&self.0)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Wrote {
    Done(String),
    Already,
    Unsure(Why),
    Unreached(Why),
    Refused(Why),
}

impl Wrote {
    pub fn landed(self) -> Result<String, HostError> {
        match self {
            Wrote::Done(id) => Ok(id),
            Wrote::Already => Ok(String::new()),
            Wrote::Unsure(why) | Wrote::Unreached(why) | Wrote::Refused(why) => {
                Err(HostError::from_line(why.0))
            }
        }
    }
}
