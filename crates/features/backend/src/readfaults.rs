use std::time::Duration;

use tokio::time::Instant;

use crate::dbwatch::ReadKind;
use crate::readhealth::ReadHealth;

pub const AGAIN: Duration = Duration::from_secs(2);

#[derive(Debug, Default, PartialEq, Eq)]
enum Told {
    #[default]
    Nothing,
    Unkept,
    Kept,
}

#[derive(Debug, Default)]
pub struct ReadFaults {
    row: u32,
    told: Told,
    worked: bool,
    page_failed: bool,
    reading: ReadKind,
    again: Option<(Instant, ReadKind)>,
}

impl ReadFaults {
    pub fn failed(&mut self, now: Instant, why: String) -> Option<ReadHealth> {
        self.row += 1;
        self.page_failed |= self.reading == ReadKind::Full;
        if self.row == 1 {
            self.again = Some((now + AGAIN, self.reading));
            return None;
        }
        match self.told {
            Told::Nothing => {
                self.told = Told::Unkept;
                Some(ReadHealth::Failing(why))
            }
            Told::Unkept => Some(ReadHealth::StillFailing(why)),
            Told::Kept => None,
        }
    }

    pub fn kept(&mut self) {
        if self.told == Told::Unkept {
            self.told = Told::Kept;
        }
    }

    pub fn worked(&mut self) -> Option<ReadHealth> {
        if self.page_failed && self.reading == ReadKind::Icon {
            return None;
        }
        self.page_failed = false;
        self.row = 0;
        self.again = None;
        let tell = !self.worked || self.told != Told::Nothing;
        self.worked = true;
        self.told = Told::Nothing;
        tell.then_some(ReadHealth::Works)
    }

    pub fn due(&self) -> Option<Instant> {
        self.again.map(|(at, _)| at)
    }

    pub fn fire(&mut self) -> Option<ReadKind> {
        self.again.take().map(|(_, kind)| kind)
    }

    pub fn reading(&self) -> ReadKind {
        self.reading
    }

    pub fn started(&mut self, kind: ReadKind) {
        self.reading = kind;
        self.again = None;
    }
}

#[cfg(test)]
#[path = "tests/readfaults.rs"]
mod tests;
