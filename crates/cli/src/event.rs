use std::io::{IsTerminal, Read};

use prw_sessions::event::Event;
use prw_types::failure::{usage, Reply};
use prw_types::statedir::StateDir;

use crate::adapters::Adapters;

pub struct EventWord<'a> {
    pub state_dir: &'a StateDir,
    pub adapters: &'a Adapters,
}

impl EventWord<'_> {
    pub fn run(&self, id: &str, word: &str) -> Reply {
        let board = self.adapters.board();
        Event::of(
            self.state_dir,
            self.adapters.sessions(),
            self.adapters.programs(),
            board.signed_in().then_some(board),
            id,
        )
        .apply(word, &Self::hook_input())
        .map_err(usage)
    }

    fn hook_input() -> String {
        let mut text = String::new();
        if !std::io::stdin().is_terminal() {
            let _ = std::io::stdin().read_to_string(&mut text);
        }
        text
    }
}
