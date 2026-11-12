//! `App`: the whole of PR Watch as one type over one state folder. It owns the `Registry` that each feature fills
//! through its `register`, and its verbs are what `prw` does: `run` does one call, `check` looks at GitHub once and
//! `serve` runs the page's server. A feature crate never names it: the loop of `prw serve` knows it as the one that
//! checks.
mod act;
mod acts;
mod check;
mod serve;
mod settings;

use std::path::PathBuf;
use std::sync::Arc;

use prw_core::action::Action;
use prw_core::store::Store;
use prw_core::table::Registry;
use prw_core::wire::{usage, Args, Reply};

use crate::{help, settingswords};
use settings::Settings;

pub struct App {
    state_dir: PathBuf,
    settings: Settings,
    store: Store,
    /// Shared with the page's server once `serve` runs.
    registry: Arc<Registry>,
}

impl App {
    /// The app over `state_dir`. Each feature's tables, and its steps of one place in the check, keep the order the
    /// crates are called here: the chat sweep and the old state run before the sessions' steps.
    pub fn new(state_dir: PathBuf) -> App {
        let mut registry = Registry::default();
        prw_pr::register(&mut registry);
        prw_tickets::register(&mut registry);
        prw_chat::register(&mut registry);
        prw_errors::register(&mut registry);
        prw_sessions::register(&mut registry);
        prw_push::register(&mut registry);
        prw_rebase::register(&mut registry);
        prw_fix::register(&mut registry);
        prw_reviews::register(&mut registry);
        prw_merge::register(&mut registry);
        App {
            settings: Settings::of(&state_dir),
            store: Store::of(&state_dir),
            state_dir,
            registry: Arc::new(registry),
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

#[cfg(test)]
mod tests {
    use prw_core::check::Place;

    use super::*;

    #[test]
    fn the_app_registers_the_story_line_one_step_for_each_switch_and_four_for_after() {
        let app = App::new(PathBuf::new());
        let steps = |place| app.registry.steps(place).count();
        assert_eq!(steps(Place::Before), 1);
        for switch in [
            Place::Push,
            Place::Rebase,
            Place::Fix,
            Place::Reviews,
            Place::Merge,
        ] {
            assert_eq!(steps(switch), 1, "{switch:?}");
        }
        assert_eq!(steps(Place::After), 4);
    }

    #[test]
    fn the_app_registers_one_step_for_each_place_that_works_on_the_pictures() {
        let app = App::new(PathBuf::new());
        for place in [Place::Read, Place::Base, Place::Cards] {
            assert_eq!(app.registry.steps(place).count(), 1, "{place:?}");
        }
    }

    #[test]
    fn the_app_reads_a_state_folder_with_nothing_in_it_as_no_repos_push_and_fix_on_merge_off() {
        let app = App::new(PathBuf::from("/no/such/state/folder"));
        assert!(app.settings.watched().is_empty());
        assert!(app.settings.auto_push() && app.settings.auto_fix());
        assert!(!app.settings.auto_merge());
    }

    #[test]
    fn the_app_opens_its_database_in_its_state_folder_and_makes_the_folder() {
        let folder = std::env::temp_dir().join(format!("prw-app-store-{}", std::process::id()));
        let app = App::new(folder.clone());
        app.store.open().unwrap();
        assert!(folder.join("pr-watch.db").is_file());
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
