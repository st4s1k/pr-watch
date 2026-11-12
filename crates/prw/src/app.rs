//! `App`: the whole of PR Watch as one type over one state folder. It owns the `Registry` that each feature fills
//! through its `register`, and its verbs are what `prw` does: `run` does one call, `check` looks at GitHub once and
//! `serve` runs the page's server. A feature crate never names it: the loop of `prw serve` knows it as the one that
//! checks.
mod act;
mod acts;
mod check;
mod serve;
mod settings;

use std::sync::Arc;

use prw_core::action::Action;
use prw_core::clock;
use prw_core::settings::Repo;
use prw_core::statedir::StateDir;
use prw_core::store::{Connection, Store};
use prw_core::table::Registry;
use prw_core::wire::{refused, usage, Args, Failure, Reply};
use prw_pr::engine::Ctx;

use crate::{help, settingswords};
use settings::Settings;

pub struct App {
    state_dir: StateDir,
    settings: Settings,
    store: Store,
    /// Shared with the page's server once `serve` runs.
    registry: Arc<Registry>,
}

impl App {
    /// The app over `state_dir`. Each feature's tables, and its steps of one place in the check, keep the order the
    /// crates are called here: the chat sweep and the old state run before the sessions' steps.
    pub fn new(state_dir: StateDir) -> App {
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

    /// The folder the app keeps its state in.
    pub fn state_dir(&self) -> &StateDir {
        &self.state_dir
    }

    /// The app's database, opened.
    pub fn open(&self) -> Result<Connection, Failure> {
        self.store.open().map_err(usage)
    }

    /// The tables and the steps the features registered.
    pub fn registry(&self) -> &Registry {
        &self.registry
    }

    /// What a feature takes of a call: the database, the tables, the clock and the three global switches.
    pub fn ctx<'a>(&'a self, conn: &'a mut Connection) -> Ctx<'a> {
        Ctx {
            conn,
            reg: &self.registry,
            now: clock::now(),
            auto_push: self.settings.auto_push(),
            auto_fix: self.settings.auto_fix(),
            auto_merge: self.settings.auto_merge(),
        }
    }

    /// The repo the app watches that `name` names.
    pub fn watched(&self, name: &str) -> Result<Repo, Failure> {
        self.settings
            .repo_called(name)
            .ok_or_else(|| refused(format!("{name} is not a repo prw watches")))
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
        let app = App::new(StateDir::new(""));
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
        let app = App::new(StateDir::new(""));
        for place in [Place::Read, Place::Base, Place::Cards] {
            assert_eq!(app.registry.steps(place).count(), 1, "{place:?}");
        }
    }

    #[test]
    fn the_app_reads_a_state_folder_with_nothing_in_it_as_no_repos_push_and_fix_on_merge_off() {
        let app = App::new(StateDir::new("/no/such/state/folder"));
        assert!(app.settings.watched().is_empty());
        assert!(app.settings.auto_push() && app.settings.auto_fix());
        assert!(!app.settings.auto_merge());
    }

    #[test]
    fn the_app_opens_its_database_in_its_state_folder_and_makes_the_folder() {
        let folder = std::env::temp_dir().join(format!("prw-app-store-{}", std::process::id()));
        let app = App::new(StateDir::new(folder.clone()));
        app.store.open().unwrap();
        assert!(folder.join("pr-watch.db").is_file());
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn the_app_refuses_a_repo_it_does_not_watch_by_name() {
        let app = App::new(StateDir::new("/no/such/state/folder"));
        let refused = app.watched("orders").unwrap_err();
        assert!(refused.line.contains("orders is not a repo prw watches"));
    }

    #[test]
    fn the_app_finds_a_watched_repo_by_name_and_gives_each_call_the_switches_of_its_config() {
        let folder = std::env::temp_dir().join(format!("prw-app-ctx-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(
            folder.join("config.json"),
            r#"{"repos":[{"repo":"acme/orders"}],"auto_merge":{"on":true},"auto_push":{"on":false}}"#,
        )
        .unwrap();
        let app = App::new(StateDir::new(folder.clone()));
        assert_eq!(app.watched("orders").unwrap().repo, "acme/orders");
        let mut conn = app.open().unwrap();
        let ctx = app.ctx(&mut conn);
        assert!(ctx.auto_merge && !ctx.auto_push);
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
