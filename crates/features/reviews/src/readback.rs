use std::time::Duration;

use prw_core::githost::{Why, Wrote};
use prw_core::HostError;
use prw_types::clock;

use crate::Error;

const SETTLE: Duration = Duration::from_secs(5);

pub(crate) enum ReadBack {
    Landed(String),
    Missing(Why),
    Unread(Error),
    Failed(HostError),
}

impl ReadBack {
    pub(crate) fn of(wrote: Wrote, found: impl FnOnce() -> Result<Option<String>, Error>) -> Self {
        let Wrote::Unsure(why) = wrote else {
            return wrote.landed().map_or_else(Self::Failed, Self::Landed);
        };
        match found() {
            Ok(Some(id)) => Self::Landed(id),
            Ok(None) => Self::Missing(why),
            Err(error) => Self::Unread(error),
        }
    }

    pub(crate) fn settled(
        wrote: Wrote,
        mut found: impl FnMut() -> Result<Option<String>, Error>,
        pause: &dyn Fn(Duration),
    ) -> Self {
        let first = Self::of(wrote, &mut found);
        let Self::Missing(why) = first else {
            return first;
        };
        pause(SETTLE);
        Self::of(Wrote::Unsure(why), found)
    }

    pub(crate) fn sleep(wait: Duration) {
        std::thread::sleep(clock::real(wait.as_secs_f64()));
    }

    pub(crate) fn landed(self) -> Result<String, Error> {
        match self {
            Self::Landed(id) => Ok(id),
            Self::Missing(why) => Err(HostError::from_line(why.0).into()),
            Self::Unread(error) => Err(error),
            Self::Failed(error) => Err(error.into()),
        }
    }
}
