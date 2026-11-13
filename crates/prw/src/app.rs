//! `App`: the whole of PR Watch as one type over one state folder. It owns the `Registry` that each feature fills
//! through its `register`, and its verbs are what `prw` does: `run` does one call, `check` looks at GitHub once and
//! `serve` runs the page's server. A feature crate never names it: the loop of `prw serve` knows it as the one that
//! checks.
mod acts;

use prw_core::config::Settings;
use std::sync::Arc;

use prw_core::action::Action;
use prw_core::check::{Place, Round};
use prw_core::daily::Daily;
use prw_core::prkey::PrKey;
use prw_core::settings::Repo;
use prw_core::statedir::StateDir;
use prw_core::store::{Connection, Store};
use prw_core::table::Registry;
use prw_core::wire::{self, refused, usage, Args, Failure, Reply};
use prw_core::{keep, log};
use prw_pr::check::{Check, Progress, Report, Said};
use prw_pr::engine::{Answer, Ctx};
use prw_pr::pictures;
use prw_pr::read::Repos;
use prw_push::checkout::Press;
use prw_tickets::ticket::Ticket;

use crate::{
    cards, chatwords, errorwords, fixwords, flowwords, follow, help, installwords, mergewords,
    passwords, pushwords, rebasewords, reviewwords, sessions, settingswords, state, tickets,
    ticketwords, updatewords, watchwords, words,
};

pub struct App {
    state_dir: StateDir,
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
        Ctx::new(
            conn,
            &self.registry,
            &self.state_dir,
            &Settings::of(&self.state_dir),
        )
    }

    /// The repo the app watches that `name` names.
    pub fn watched(&self, name: &str) -> Result<Repo, Failure> {
        Settings::of(&self.state_dir)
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

    fn act(self, args: &Args, command: &[String], action: Action) -> Reply {
        let state_dir = &self.state_dir;
        match action {
            Action::Version => Ok(words::version(args)),
            Action::Db => words::db(&self, args),
            Action::Paths => Ok(words::paths(state_dir, args)),
            Action::Tables => Ok(words::tables(&self, args)),
            Action::State(said) => state::run(&self, args, said),
            Action::Flow(said) => flowwords::run(&self, args, said),
            Action::Check => self.check_once(args),
            Action::LogsRotate => words::rotate(state_dir),
            Action::LogsOpen(name) => follow::open_log(state_dir, name),
            Action::EventsFollow => follow::events(&self),
            Action::Report { text, number } => errorwords::report(&self, args, text, number),
            Action::Errors => errorwords::errors(&self, args),
            Action::ErrorsAck(ids) => errorwords::acknowledge(&self, args, ids),
            Action::Health => errorwords::health(&self, args),
            Action::Daily => Daily::new(state_dir).run(self.registry()),
            Action::Serve => self.serve(args),
            Action::Quit => prw_serve::Serve::of(state_dir).quit(),
            Action::Press(button) => prw_serve::Serve::of(state_dir).press(button, args.json()),
            Action::Cards => cards::run(&self, args),
            Action::Host(id) => sessions::host(state_dir, args, id, command),
            Action::Attach(id) => sessions::attach(state_dir, id),
            Action::Send { id, text } => sessions::send(state_dir, id, &text.join(" ")),
            Action::Screen(id) => sessions::screen(state_dir, args, id),
            Action::Sessions => sessions::list(&self, args),
            Action::ChatSessions(said) => chatwords::sessions(&self, said),
            Action::SessionsStart(kind) => sessions::start_job(state_dir, args, kind),
            Action::SessionsRestart { id, text } => sessions::restart(&self, id, &text.join(" ")),
            Action::SessionsTell { pr, text } => sessions::tell(&self, pr, &text.join(" ")),
            Action::Chat(said) => chatwords::chat(&self, args, said),
            Action::TicketDraft(said) => chatwords::ticket_draft(&self, said),
            Action::ReadRefs(said) => settingswords::read_refs(state_dir, args, said),
            Action::Read(said) => chatwords::read(&self, said),
            Action::Event { id, word } => sessions::event(state_dir, id, word),
            Action::SessionStart => sessions::session_start(&self, args),
            Action::GuardWords(kind) => prw_guard::kind_words(args, kind),
            Action::MacWaits => prw_guard::mac_waits(state_dir, args),
            Action::Checkout(pr) => pushwords::checkout(&self, pr),
            Action::CheckoutKeep(pr) => pushwords::checkout_press(&self, pr, Press::Keep),
            Action::CheckoutThrow(pr) => pushwords::checkout_press(&self, pr, Press::Throw),
            Action::FixesStaged(pr) => pushwords::fixes_staged(&self, args, pr),
            Action::Reply { pr, id, text } => {
                pushwords::reply(&self, args, (pr, id), &text.join(" "))
            }
            Action::ReplyDrop { pr, id, text } => pushwords::reply_drop(&self, (pr, id), text),
            Action::PrEdit(pr) => pushwords::pr_edit(&self, args, pr),
            Action::Switch { key, name, value } => pushwords::switch(&self, key, name, value),
            Action::Conflict(said) => rebasewords::run(&self, args, said),
            Action::Fix(said) => fixwords::run(&self, args, said),
            Action::ReviewQueue(said) => reviewwords::run(&self, said),
            Action::Review(said) => passwords::run(&self, args, said),
            Action::Merge(said) => mergewords::run(&self, args, said),
            Action::Jira(said) => prw_jira::run(state_dir, args, said),
            Action::Ticketboard(said) => prw_ticketboard::run(state_dir, said),
            Action::Tickets => tickets::run(&self, args),
            Action::Ticket(said) => ticketwords::run(&self, args, said),
            Action::NotifyTest => settingswords::notify_test(),
            Action::AutoReviewHours(said) => settingswords::hours(state_dir, said),
            Action::Switches { repo, number } => {
                settingswords::pr_switches(state_dir, args, repo, number)
            }
            Action::Config(key) => settingswords::config(state_dir, key),
            Action::Rules => settingswords::rules(args),
            Action::InstallOldFiles => installwords::old_files(state_dir, args),
            Action::InstallSwitch => installwords::switch(&self, args),
            Action::Install => installwords::install(state_dir, args),
            Action::Uninstall => installwords::uninstall(state_dir, args),
            Action::Setup => installwords::setup(state_dir),
            Action::Watch(said) => watchwords::run(&self, said),
            Action::Update(said) => updatewords::run(state_dir, args, said),
            Action::WritingCheck(paths) => prw_writing::run(paths),
        }
    }

    fn serve(self, args: &Args) -> Reply {
        prw_switch::Switch::new(&self.state_dir, &self.registry).on_start();
        let app = Arc::new(self);
        let kept = app.state_dir.clone();
        prw_serve::run(
            &app.state_dir,
            args,
            app.registry.clone(),
            app.clone(),
            Box::new(move || prw_switch::on_listen(&kept)),
        )
    }

    /// `prw check --once [--json]`: the check, told as text or as JSON.
    fn check_once(&self, args: &Args) -> Reply {
        if !args.has("--once") {
            return Err(usage("usage: prw check --once [--json]"));
        }
        let report = self.check(&mut |_| {})?;
        Ok(if args.json() {
            wire::json(report.json())
        } else {
            report.text()
        })
    }

    /// The read. The old rows fold first, then `repos` are read on GitHub.
    fn read(&self, ctx: &mut Ctx, repos: &[Repo]) -> Result<Repos, Failure> {
        ctx.fold_old_rows(repos)?;
        // beside the old-rows fold: the park a refused claim left on a ticket's step
        Ticket::unpark_claimed(ctx.conn)?;
        Repos::read(ctx, &self.state_dir, repos)
    }

    /// The cards. The pictures are made ready, then the names and each PR's picture are written, and the reviews mark
    /// each repo read for the first time. It gives the count of names kept and each PR's answer.
    fn cards(
        &self,
        ctx: &mut Ctx,
        repos: &[Repo],
        read: &mut Repos,
    ) -> Result<(usize, Vec<Answer>), Failure> {
        read.finish(ctx, repos);
        let names = keep::put_names(ctx.conn, &read.names, ctx.now)?;
        let answers = pictures::apply(ctx, &read.found)?;
        let read_well = |repo: &Repo| !read.failed.iter().any(|(name, _)| *name == repo.name);
        let looked: Vec<(String, bool)> = repos
            .iter()
            .map(|repo| (repo.name.clone(), read_well(repo)))
            .collect();
        prw_reviews::firstlook::mark(ctx, &self.state_dir, &looked, &read.seen, &read.found)?;
        Ok((names, answers))
    }
}

// `App::act`: the word dispatch. Each arm is one call on the file that owns the action's words.

// `App::serve`: `prw serve`, the page's server, with the switch's steps before it starts and once it listens. The
// server's check loop gets the app as the one that checks.

// `App::check`: one check of GitHub, for `prw check --once [--json]` and for the loop of `prw serve`. It goes through
// the read, the cards and the act, then the Jira read and the sweeps. The app asks each owner itself for what hands
// back a value: the tickets for the Jira step, the reviews for the first look and the passes in line.
impl Check for App {
    /// One check, now, on the app's own database.
    fn check(&self, progress: &mut dyn FnMut(Progress)) -> Result<Report, Failure> {
        let mut conn = self.open()?;
        let settings = Settings::of(&self.state_dir);
        let repos = settings.watched();
        let mut ctx = Ctx::new(&mut conn, &self.registry, &self.state_dir, &settings);
        let mut read = self.read(&mut ctx, &repos)?;
        progress(Progress::Read { repos: &read.timed });
        let (names, answers) = self.cards(&mut ctx, &repos, &mut read)?;
        progress(Progress::Cards {
            cards: read.found.len(),
        });
        let mut round = ctx.round(&repos, &read.failed, &mut read.found);
        let lines = acted(&mut round, &answers);
        progress(Progress::Act { lines });
        let jira = prw_tickets::check(round.state_dir, round.registry, round.conn, round.now);
        round.run(Place::After);
        let report = read.report(repos.len(), names, answers, jira);
        log::action(report.summary().trim_end());
        Ok(report)
    }

    /// The review passes the drop cut off are paused. A database that does not open is left for the next check.
    fn offline(&self) {
        if let Ok(mut conn) = self.open() {
            let mut ctx = self.ctx(&mut conn);
            prw_reviews::act::offline(&mut ctx, &self.state_dir);
        }
    }
}

/// The act, and what it did as lines. The steps on the written cards run first. Then the story line, so a message told
/// in this check carries the PRs' state as it is now. Then the switches act, each on its own so its log is its own.
/// Their lines are shown as rebase, reviews, merge, push. Last comes one line for each PR whose card moved, parked or
/// started a job.
fn acted(round: &mut Round, answers: &[Answer]) -> Vec<Said> {
    round.run(Place::Cards);
    round.run(Place::Before);
    let push = said(round, Place::Push);
    let rebase = said(round, Place::Rebase);
    round.run(Place::Fix);
    let reviews = said(round, Place::Reviews);
    let merge = said(round, Place::Merge);
    let queued = prw_reviews::act::queued(&Ctx::of(round));
    let mut lines = acts::lines(&[rebase, reviews, merge, push], queued);
    lines.extend(
        answers
            .iter()
            .filter(|answer| answer.moved || answer.parked || answer.start.is_some())
            .map(|answer| {
                (
                    format!("{}: {}", PrKey::shown_of(&answer.key), answer.state),
                    answer.parked,
                )
            }),
    );
    lines
}

/// The lines the steps of `place` wrote in the actions log.
fn said(round: &mut Round, place: Place) -> Vec<String> {
    log::captured(|| round.run(place)).1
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
        assert!(Settings::of(&app.state_dir).watched().is_empty());
        assert!(
            Settings::of(&app.state_dir).auto_push() && Settings::of(&app.state_dir).auto_fix()
        );
        assert!(!Settings::of(&app.state_dir).auto_merge());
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
