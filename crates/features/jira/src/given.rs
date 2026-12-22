use prw_action::wire::NO_WORDS;
use prw_core::ticketboard::TicketBoard;
use prw_types::failure::Failure;

use crate::wiki::Wiki;
use crate::words::Words;

#[derive(Debug, PartialEq, Eq)]
pub enum Given {
    Missing,
    Nothing,
    Said(Words),
}

impl Given {
    pub fn alone(key: &str) -> String {
        format!("ticket-workflow jira transition {key} --words <file>")
    }

    pub fn read(
        flag: Option<&str>,
        heading: Option<&str>,
        board: Option<&dyn TicketBoard>,
    ) -> Result<Given, Failure> {
        let words = match flag {
            None => return Ok(Given::Missing),
            Some(NO_WORDS) => return Ok(Given::Nothing),
            Some(file) => Words::parse(&Wiki::read(file)?, heading)?,
        };
        Ok(Given::Said(match board {
            Some(board) => words.filled(board)?,
            None => words,
        }))
    }
}
