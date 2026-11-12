//! `App`: the whole of PR Watch as one type over one state folder. It owns the `Registry` that each feature fills
//! through its `register`, and its verbs are what `prw` does: `run` does one call, `check` looks at GitHub once and
//! `serve` runs the page's server. A feature crate never names it.
mod act;
mod check;
mod serve;

use std::path::PathBuf;

use prw_core::action::Action;
use prw_core::table::Registry;
use prw_core::wire::{usage, Args, Reply};

use crate::{help, settingswords};

pub struct App {
    state_dir: PathBuf,
    registry: Registry,
}

impl App {
    /// The app over `state_dir`, with each feature's tables in the order the crates are called here.
    pub fn new(state_dir: PathBuf) -> App {
        let mut registry = Registry::default();
        prw_pr::register(&mut registry);
        prw_tickets::register(&mut registry);
        prw_sessions::register(&mut registry);
        prw_reviews::register(&mut registry);
        App {
            state_dir,
            registry,
        }
    }

    /// One call of `prw`: its words are parsed once into an `Action`, and `act` does it.
    pub fn run(self, args: &Args, command: &[String]) -> Reply {
        let words = args.words();
        if args.has("--help") {
            return help::answer(&words);
        }
        match (Action::parse(&words, args), words.as_slice()) {
            (Some(action), _) => self.act(args, command, action),
            // the switches are the settings' own words, `<id>-on` and `<id>-off`
            (None, [word, rest @ ..]) if settingswords::is_switch(word) => {
                settingswords::switch(&self.state_dir, word, rest)
            }
            (None, _) => Err(usage(help::unknown(&words))),
        }
    }
}
