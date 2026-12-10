use prw_action::action::Word;
use prw_cli::help::WordList;
use prw_core::session::Tool;

use crate::settingswords::SettingsWords;

pub struct OwnWords;

impl OwnWords {
    pub const LIST: WordList = WordList {
        tool: Tool::TicketWorkflow,
        listed: Word::listed,
        switches: Some(SettingsWords::is_switch),
    };
}

#[cfg(test)]
#[path = "tests/help.rs"]
mod tests;
