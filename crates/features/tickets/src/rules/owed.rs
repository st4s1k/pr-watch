use super::keptowed::KeptOwed;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Owes {
    Nothing,
    Session,
    Resume,
    You { late: bool },
}

pub struct Story {
    pub just_ended: bool,
    pub all_over: bool,
    pub qa_empty: bool,
}

pub struct Owed<'a> {
    pub story: Story,
    pub finishes: bool,
    pub live: bool,
    pub resumable: bool,
    pub kept: Option<&'a KeptOwed>,
    pub waited: i64,
    pub limit: i64,
}

impl Owed<'_> {
    pub fn decide(&self) -> Owes {
        let story = &self.story;
        let started = story.just_ended || self.kept.is_some();
        if !(self.finishes && story.all_over && story.qa_empty && started) {
            return Owes::Nothing;
        }
        let resumed = self.kept.is_some_and(|kept| kept.resumed);
        let late = self.kept.is_some() && self.waited >= self.limit;
        if self.live && !(resumed && late) {
            return Owes::Session;
        }
        if resumed || !self.resumable {
            return Owes::You { late };
        }
        Owes::Resume
    }
}

#[cfg(test)]
#[path = "tests/owed.rs"]
mod tests;
