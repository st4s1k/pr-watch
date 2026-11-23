//! `App`: the whole of PR Watch as one type over one state folder. It owns the `Registry` that each feature fills
//! through its `register`, and its verbs are what `prw` does: `run` does one call, `check` looks at GitHub once and
//! `serve` runs the page's server. A feature crate never names it: the loop of `prw serve` knows it as the one that
//! checks.
use std::sync::Arc;

use crate::buildwords::BuildWait;
use prw_core::action::Action;
use prw_core::check::{Place, Round};
use prw_core::config::Settings;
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
use prw_pr::pictures::Pictures;
use prw_pr::read::Repos;
use prw_push::checkout::Press;
use prw_tickets::ticket::Ticket;

use crate::acts::Acts;
use crate::chatwords::ChatWords;
use crate::errorwords::ErrorWords;
use crate::fixwords::FixWords;
use crate::flowwords::FlowWords;
use crate::follow::Seen;
use crate::help::Help;
use crate::installwords::InstallWords;
use crate::mergewords::MergeWords;
use crate::passwords::PassWords;
use crate::pushwords::PushWords;
use crate::rebasewords::RebaseWords;
use crate::reviewwords::ReviewWords;
use crate::sessions::SessionsWords;
use crate::settingswords::SettingsWords;
use crate::state::StateWords;
use crate::ticketwords::TicketWords;
use crate::updatewords::UpdateWords;
use crate::watchwords::WatchWords;
use crate::windowwords::WindowWords;
use crate::words::Words;

pub struct App {
    state_dir: StateDir,
    store: Store,
    /// Shared with the page's server once `serve` runs.
    registry: Arc<Registry>,
}

impl App {
    /// `prw jira ...`: a QA note waits while a subtask of the story is open (the session of the story's last merge
    /// writes it, see `prw_tickets::qa_waits`); every other word goes to prw-jira.
    fn jira(
        &self,
        args: &Args,
        said: prw_core::action::Parsed<prw_core::action::JiraWord>,
    ) -> Reply {
        if let Ok(prw_core::action::JiraWord::Qa { key, .. }) = &said {
            if let Some(line) = prw_tickets::qa_waits(key, &self.open()?) {
                return Err(refused(line));
            }
        }
        prw_jira::Word::new(self.state_dir(), args).run(said)
    }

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
        if args.has("--help") || matches!(words.as_slice(), ["help"] | ["-h"]) {
            return Help { words: &words }.answer();
        }
        match (Action::parse(&words, args), words.as_slice()) {
            (Some(action), _) => self.act(args, command, action),
            // the switches are the settings' own words, `<id>-on` and `<id>-off`
            (None, [word, rest @ ..]) if SettingsWords::is_switch(word) => SettingsWords {
                state_dir: self.state_dir(),
                args,
            }
            .switch(word, rest),
            (None, _) => Err(usage(Help { words: &words }.unknown())),
        }
    }

    /// The word dispatch. Each arm is one call on the file that owns the action's words.
    fn act(self, args: &Args, command: &[String], action: Action) -> Reply {
        let state_dir = &self.state_dir;
        let app = &self;
        match action {
            Action::Version => Ok(Words { app, args }.version()),
            Action::Db => Words { app, args }.db(),
            Action::Paths => Ok(Words { app, args }.paths()),
            Action::Tables => Ok(Words { app, args }.tables()),
            Action::State(said) => StateWords { app, args }.run(said),
            Action::Flow(said) => FlowWords { app, args }.run(said),
            Action::Check => self.check_once(args),
            Action::LogsRotate => Words { app, args }.rotate(),
            Action::LogsOpen(name) => Words { app, args }.open_log(name),
            Action::EventsFollow => Seen::follow(app),
            Action::Report { text, number } => ErrorWords { app, args }.report(text, number),
            Action::Errors => ErrorWords { app, args }.errors(),
            Action::ErrorsAck(ids) => ErrorWords { app, args }.acknowledge(ids),
            Action::Health => ErrorWords { app, args }.health(),
            Action::Daily => Daily::new(state_dir).run(self.registry()),
            Action::Serve => self.serve(args),
            Action::Quit => prw_serve::Serve::of(state_dir).quit(),
            Action::Press(button) => prw_serve::Serve::of(state_dir).press(button, args.json()),
            Action::Cards => Words { app, args }.cards(),
            Action::Host(id) => SessionsWords { app, args }.host(id, command),
            Action::Attach(id) => SessionsWords { app, args }.attach(id),
            Action::Send { id, text } => SessionsWords { app, args }.send(id, &text.join(" ")),
            Action::Screen(id) => SessionsWords { app, args }.screen(id),
            Action::Sessions => SessionsWords { app, args }.list(),
            Action::ChatSessions(said) => ChatWords { app, args }.sessions(said),
            Action::SessionsStart(kind) => SessionsWords { app, args }.start_job(kind),
            Action::SessionsRestart { id, text } => {
                SessionsWords { app, args }.restart(id, &text.join(" "))
            }
            Action::SessionsTell { pr, text } => {
                SessionsWords { app, args }.tell(pr, &text.join(" "))
            }
            Action::Chat(said) => ChatWords { app, args }.chat(said),
            Action::TicketDraft(said) => ChatWords { app, args }.ticket_draft(said),
            Action::ReadRefs(said) => SettingsWords {
                state_dir: app.state_dir(),
                args,
            }
            .read_refs(said),
            Action::Read(said) => ChatWords { app, args }.read(said),
            Action::Event { id, word } => SessionsWords { app, args }.event(id, word),
            Action::SessionStart => SessionsWords { app, args }.session_start(),
            Action::GuardWords(kind) => prw_guard::KindWords::kind_words(args, kind),
            Action::MacWaits => prw_guard::mac_waits(state_dir, args),
            Action::WaitBuild => BuildWait::word().run(),
            Action::Checkout(pr) => PushWords { app, args }.checkout(pr),
            Action::CheckoutKeep(pr) => PushWords { app, args }.checkout_press(pr, Press::Keep),
            Action::CheckoutThrow(pr) => PushWords { app, args }.checkout_press(pr, Press::Throw),
            Action::FixesStaged(pr) => PushWords { app, args }.fixes_staged(pr),
            Action::Reply { pr, id, text } => {
                PushWords { app, args }.reply(pr, id, &text.join(" "))
            }
            Action::ReplyDrop { pr, id, text } => PushWords { app, args }.reply_drop(pr, id, text),
            Action::PrEdit(pr) => PushWords { app, args }.pr_edit(pr),
            Action::Switch { key, name, value } => PushWords { app, args }.switch(key, name, value),
            Action::Conflict(said) => RebaseWords { app, args }.run(said),
            Action::Fix(said) => FixWords { app, args }.run(said),
            Action::ReviewQueue(said) => ReviewWords { app }.run(said),
            Action::Review(said) => PassWords { app, args }.run(said),
            Action::Merge(said) => MergeWords { app, args }.run(said),
            Action::Jira(said) => self.jira(args, said),
            Action::Tickets => Words { app, args }.tickets(),
            Action::Claims => TicketWords { app, args }.claims(),
            Action::Ticket(said) => TicketWords { app, args }.run(said),
            Action::NotifyTest => SettingsWords::notify_test(),
            Action::AutoReviewHours(said) => SettingsWords {
                state_dir: app.state_dir(),
                args,
            }
            .hours(said),
            Action::Switches { repo, number } => SettingsWords {
                state_dir: app.state_dir(),
                args,
            }
            .pr_switches(repo, number),
            Action::Config(key) => SettingsWords {
                state_dir: app.state_dir(),
                args,
            }
            .config(key),
            Action::Rules => SettingsWords {
                state_dir: app.state_dir(),
                args,
            }
            .rules(),
            Action::InstallOldFiles => InstallWords { app, args }.old_files(),
            Action::InstallSwitch => InstallWords { app, args }.switch(),
            Action::Install => InstallWords { app, args }.install(),
            Action::Uninstall => InstallWords { app, args }.uninstall(),
            Action::Setup => InstallWords { app, args }.setup(),
            Action::UiKit => InstallWords { app, args }.ui_kit(),
            Action::Window {
                app: is_app,
                relaunched,
            } => WindowWords { app }.open(is_app, relaunched),
            Action::WindowNotify(json) => WindowWords::notify(json),
            Action::WindowIcon { path, size } => WindowWords::icon(path, size),
            Action::Watch(said) => WatchWords::of(app)?.run(said),
            Action::Update(said) => UpdateWords {
                state_dir: app.state_dir(),
                args,
            }
            .run(said),
            Action::WritingCheck(paths) => prw_writing::Check::run(paths),
        }
    }

    /// `prw serve`, the page's server, with the switch's steps before it starts and once it listens. The server's
    /// check loop gets the app as the one that checks.
    fn serve(self, args: &Args) -> Reply {
        prw_switch::Switch::new(&self.state_dir, &self.registry).on_start();
        let app = Arc::new(self);
        let kept = app.state_dir.clone();
        prw_serve::run(
            &app.state_dir,
            args,
            app.registry.clone(),
            app.clone(),
            Box::new(move || prw_switch::OldFiles::new(&kept).on_listen()),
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
        let names = keep::Keep::on(ctx.conn).put_names(&read.names, ctx.now)?;
        let answers = Pictures::of(&read.found).apply(ctx)?;
        let read_well = |repo: &Repo| !read.failed.iter().any(|(name, _)| *name == repo.name);
        let looked: Vec<(String, bool)> = repos
            .iter()
            .map(|repo| (repo.name.clone(), read_well(repo)))
            .collect();
        prw_reviews::FirstLook::mark(ctx, &self.state_dir, &looked, &read.seen, &read.found)?;
        Ok((names, answers))
    }

    /// The act, and what it did as lines. The steps on the written cards run first. Then the story line, so a message told
    /// in this check carries the PRs' state as it is now. Then the switches act, each on its own so its log is its own.
    /// Their lines are shown as rebase, reviews, merge, push. Last comes one line for each PR whose card moved, parked or
    /// started a job.
    fn acted(round: &mut Round, answers: &[Answer]) -> Vec<Said> {
        round.run(Place::Cards);
        round.run(Place::Before);
        let push = Self::said(round, Place::Push);
        let rebase = Self::said(round, Place::Rebase);
        round.run(Place::Fix);
        let reviews = Self::said(round, Place::Reviews);
        let merge = Self::said(round, Place::Merge);
        let queued = prw_reviews::Act::queued(&Ctx::of(round));
        let mut lines = Acts([rebase, reviews, merge, push]).lines(queued);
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
}

impl Check for App {
    /// One check of GitHub, for `prw check --once [--json]` and for the loop of `prw serve`. It goes through the read,
    /// the cards and the act, then the Jira read and the sweeps. The app asks each owner itself for what hands back a
    /// value: the tickets for the Jira step, the reviews for the first look and the passes in line.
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
        let lines = Self::acted(&mut round, &answers);
        progress(Progress::Act { lines });
        let jira = prw_tickets::Check {
            state_dir: round.state_dir,
            now: round.now,
        }
        .run(round.registry, round.conn);
        round.run(Place::After);
        let report = read.report(repos.len(), names, answers, jira);
        log::action(report.summary().trim_end());
        Ok(report)
    }

    /// The review passes the drop cut off are paused. A database that does not open is left for the next check.
    fn offline(&self) {
        if let Ok(mut conn) = self.open() {
            let mut ctx = self.ctx(&mut conn);
            prw_reviews::Act::offline(&mut ctx, &self.state_dir);
        }
    }
}

#[cfg(test)]
#[path = "tests/app.rs"]
mod tests;
