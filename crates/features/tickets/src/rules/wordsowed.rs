use prw_jira::Given;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QaSeen {
    Written,
    Empty,
}

pub struct WordsOwed<'a> {
    pub key: &'a str,
    pub finishes: bool,
    pub last_merge: bool,
    pub qa: Option<QaSeen>,
    pub given: &'a Given,
}

impl WordsOwed<'_> {
    pub fn at_done(&self) -> Result<(), String> {
        let key = self.key;
        match self.given {
            Given::Missing
                if self.finishes && self.last_merge && self.qa == Some(QaSeen::Empty) =>
            {
                Err(format!(
                    "{key}: the story's For QA is not written. Give it: `step {key} done --words <file>` (the QA note), or `--words none`"
                ))
            }
            Given::Said(_) if !self.last_merge => Err(format!(
                "{key}: the story's For QA is not yours, because another subtask of it is still open: say `step {key} done`"
            )),
            Given::Missing | Given::Nothing | Given::Said(_) => Ok(()),
        }
    }
}

#[cfg(test)]
#[path = "tests/wordsowed.rs"]
mod tests;
