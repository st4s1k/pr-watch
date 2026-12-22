use std::time::Duration;

use tokio::time::Instant;

use crate::dbwatch::ReadKind;
use crate::readhealth::ReadHealth;

pub const AGAIN: Duration = Duration::from_secs(2);

#[derive(Debug, Default)]
pub struct ReadFaults {
    row: u32,
    told: bool,
    worked: bool,
    page_failed: bool,
    reading: ReadKind,
    again: Option<(Instant, ReadKind)>,
}

impl ReadFaults {
    pub fn failed(&mut self, now: Instant, why: String) -> Option<ReadHealth> {
        self.row += 1;
        self.page_failed |= self.reading == ReadKind::Full;
        match self.row {
            1 => {
                self.again = Some((now + AGAIN, self.reading));
                None
            }
            2 => {
                self.told = true;
                Some(ReadHealth::Failing(why))
            }
            _ => None,
        }
    }

    pub fn worked(&mut self) -> Option<ReadHealth> {
        if self.page_failed && self.reading == ReadKind::Icon {
            return None;
        }
        self.page_failed = false;
        self.row = 0;
        self.again = None;
        let tell = !self.worked || self.told;
        self.worked = true;
        self.told = false;
        tell.then_some(ReadHealth::Works)
    }

    pub fn due(&self) -> Option<Instant> {
        self.again.map(|(at, _)| at)
    }

    pub fn fire(&mut self) -> Option<ReadKind> {
        self.again.take().map(|(_, kind)| kind)
    }

    pub fn started(&mut self, kind: ReadKind) {
        self.reading = kind;
        self.again = None;
    }
}

#[cfg(test)]
#[path = "tests/readfaults.rs"]
mod tests;
