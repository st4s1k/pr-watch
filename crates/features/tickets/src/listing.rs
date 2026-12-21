use std::collections::BTreeMap;

use prw_core::HostError;
use prw_types::TicketKey;

use crate::Error;

#[derive(Debug, PartialEq)]
pub enum Listing {
    NotRead,
    Read {
        named: BTreeMap<String, Vec<String>>,
        failed: Vec<String>,
    },
}

impl Listing {
    pub fn naming(&self, key: &str) -> Result<Vec<String>, Error> {
        key.parse::<TicketKey>()
            .map_err(|_| Error::NoJiraKey(key.to_string()))?;
        match self {
            Self::NotRead => Err(HostError::NoProgram.into()),
            Self::Read { named, failed } => match failed.first() {
                Some(why) => Err(Error::Refused(why.clone())),
                None => Ok(named.get(key).cloned().unwrap_or_default()),
            },
        }
    }
}
