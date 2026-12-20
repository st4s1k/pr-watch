use prw_core::config::Settings;
use prw_core::jira::ticket::TicketStatus;
use prw_types::failure::Failure;

use crate::given::Given;
use crate::handover::HandOver;
use crate::wordsup::WordsUp;

pub(crate) struct MovedWords<'a> {
    pub up: WordsUp<'a>,
    pub key: &'a str,
    pub moved: bool,
}

impl MovedWords<'_> {
    fn ends_or_hands_over(&self, status: &TicketStatus) -> bool {
        self.moved
            && (HandOver::deployed(&status.name, &status.category)
                || HandOver::to_testers(&status.name, &HandOver::given(self.up.state_dir)))
    }

    pub(crate) fn line(&self, given: &Given, status: &TicketStatus) -> Result<String, Failure> {
        let finishes = Settings::of(self.up.state_dir).finishes_in_jira();
        let story = WordsUp::story(self.up.conn, self.key)?;
        Ok(match given {
            Given::Said(_) if !finishes => {
                "Finish in Jira is off: the words were not written\n".into()
            }
            Given::Said(words) => format!("{}\n", self.up.give(&story, words)?),
            Given::Missing if finishes && self.ends_or_hands_over(status) => format!(
                "Owed: the words this move changes in {story}'s status comment: `ticket-workflow jira transition {} --words <file>` or `--words none`\n",
                self.key
            ),
            Given::Missing | Given::Nothing => String::new(),
        })
    }
}

#[cfg(test)]
#[path = "tests/movedwords.rs"]
mod tests;
