use prw_store::keep::Keep;
use prw_store::store::Connection;
use prw_types::failure::Failure;

const ERROR: &str = "Can't reach the API server";

pub struct NetStop<'a> {
    conn: &'a Connection,
    id: &'a str,
}

impl<'a> NetStop<'a> {
    pub const NOTE: &'static str = "netstop";
    pub const DUE: &'static str = "due";
    pub const TOLD: &'static str = "told";
    pub const WAITS: &'static str = "waits";
    pub const BACK: &'static str = "back";

    pub fn of(conn: &'a Connection, id: &'a str) -> Self {
        Self { conn, id }
    }

    pub fn get(&self) -> Option<String> {
        Keep::on(self.conn)
            .note_get(Self::NOTE, self.id)
            .ok()
            .flatten()
    }

    pub fn put(&self, value: &str) -> Result<(), Failure> {
        Keep::on(self.conn).note_put(Self::NOTE, self.id, value)
    }

    pub fn clear(&self) -> Result<(), Failure> {
        Keep::on(self.conn).note_del(Self::NOTE, self.id)
    }

    pub fn turn_ended(&self, answer: Option<&str>) -> Result<(), Failure> {
        let Some(answer) = answer else {
            return Ok(());
        };
        let kept = self.get();
        let kept = kept.as_deref();
        if !answer.contains(ERROR) {
            return match kept {
                Some(Self::WAITS | Self::BACK) => self.put(Self::BACK),
                _ => self.clear(),
            };
        }
        match kept {
            None | Some(Self::BACK) => self.put(Self::DUE),
            Some(Self::TOLD) => self.put(Self::WAITS),
            Some(_) => Ok(()),
        }
    }
}

#[cfg(test)]
#[path = "tests/netstop.rs"]
mod tests;
