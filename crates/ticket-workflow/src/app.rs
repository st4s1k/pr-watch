use std::sync::Arc;

use crate::adapters::AppAdapters;
use crate::buildwords::BuildWait;
use crate::buttonwords::ButtonWords;
use prw_action::action::Action;
use prw_action::wire::{self, Args};
use prw_core::config::Settings;
use prw_core::log;
use prw_pr::check::{Check, Progress, Report, Said};
use prw_pr::engine::{Answer, Ctx};
use prw_pr::pictures::Pictures;
use prw_pr::read::Repos;
use prw_push::checkout::Press;
use prw_store::check::{Place, Round};
use prw_store::daily::Daily;
use prw_store::keep;
use prw_store::registry::Registry;
use prw_store::store::{Db, Store};
use prw_store::Role;
use prw_switch::{OldFiles, Switch};
use prw_tickets::ticket::Ticket;
use prw_types::failure::{refused, usage, Failure, Reply};
use prw_types::prkey::PrKey;
use prw_types::settings::Repo;
use prw_types::statedir::StateDir;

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
    pub(crate) state_dir: StateDir,
    registry: Arc<Registry>,
    adapters: Arc<AppAdapters>,
}

impl App {
    fn jira(
        &self,
        args: &Args,
        said: prw_action::action::Parsed<prw_action::action::JiraWord>,
    ) -> Reply {
        if let Ok(word) = &said {
            if prw_cli::jira::JiraReads::is_read(word) {
                return prw_cli::jira::JiraReads {
                    state_dir: &self.state_dir,
                    adapters: self.adapters.inner(),
                    args,
                }
                .run(said);
            }
            if let prw_action::action::JiraWord::Qa { key, .. } = word {
                if let Some(line) = prw_tickets::qa_waits(key, &self.open()?) {
                    return Err(refused(line));
                }
            }
        }
        prw_jira::Word::new(
            self.state_dir(),
            args,
            self.adapters.board(),
            self.adapters.git(),
            self.adapters.host(),
        )
        .run(said)
    }

    pub fn new(state_dir: StateDir) -> App {
        let adapters = Arc::new(AppAdapters::new(&state_dir));
        let mut registry = Registry::default();
        prw_pr::register(&mut registry);
        prw_tickets::register(&mut registry);
        prw_sessions::register(&mut registry);
        prw_reviews::register(&mut registry);
        Self::register_steps(&mut registry, &adapters);
        App {
            state_dir,
            registry: Arc::new(registry),
            adapters,
        }
    }

    fn register_steps(registry: &mut Registry, adapters: &Arc<AppAdapters>) {
        let a = Arc::clone(adapters);
        registry.add_step(Place::Read, move |round| {
            prw_push::carry::Carry::run(round, a.git(), a.host());
        });
        let a = Arc::clone(adapters);
        registry.add_step(Place::Read, move |round| {
            prw_rebase::Trial::run(round, a.git(), a.host());
        });
        let a = Arc::clone(adapters);
        registry.add_step(Place::Base, move |round| {
            prw_merge::Act::base(round, a.host(), a.host());
        });
        let a = Arc::clone(adapters);
        registry.add_step(Place::Cards, move |round| {
            prw_fix::Held::mark(round, a.git());
        });
        let a = Arc::clone(adapters);
        registry.add_step(Place::Cards, move |round| {
            prw_reviews::Act::sweep_old_guard(round, a.host(), a.host());
        });
        registry.add_step(Place::Cards, prw_reviews::Reread::run);
        let a = Arc::clone(adapters);
        registry.add_step(Place::Cards, move |round| {
            prw_cards::DeployRead::run(round, a.host(), a.host());
        });
        registry.add_step(Place::Before, prw_tickets::StoryLine::write);
        let a = Arc::clone(adapters);
        registry.add_step(Place::Push, move |round| {
            let board = a.board();
            prw_push::Act {
                git: a.git(),
                reads: a.host(),
                writes: a.host(),
                branches: a.host(),
                account: a.host(),
                sessions: a.sessions(),
                programs: a.programs(),
                jira: board.signed_in().then_some(board),
            }
            .run(round);
        });
        let a = Arc::clone(adapters);
        registry.add_step(Place::Rebase, move |round| {
            let board = a.board();
            prw_rebase::Act {
                git: a.git(),
                reads: a.host(),
                writes: a.host(),
                branches: a.host(),
                account: a.host(),
                sessions: a.sessions(),
                programs: a.programs(),
                claude: a.claude(),
                notifier: a.notifier(),
                jira: board.signed_in().then_some(board),
            }
            .run(round);
        });
        let a = Arc::clone(adapters);
        registry.add_step(Place::Fix, move |round| {
            let board = a.board();
            prw_fix::Act {
                git: a.git(),
                reads: a.host(),
                writes: a.host(),
                branches: a.host(),
                account: a.host(),
                sessions: a.sessions(),
                programs: a.programs(),
                claude: a.claude(),
                notifier: a.notifier(),
                jira: board.signed_in().then_some(board),
            }
            .run(round);
        });
        let a = Arc::clone(adapters);
        registry.add_step(Place::Reviews, move |round| {
            let board = a.board();
            prw_reviews::Act::run(
                round,
                &prw_reviews::RunParts {
                    reads: a.host(),
                    writes: a.host(),
                    branches: a.host(),
                    git: a.git(),
                    account: a.host(),
                    board: board.signed_in().then_some(board),
                    sessions: a.sessions(),
                    programs: a.programs(),
                    claude: a.claude(),
                    notifier: a.notifier(),
                },
            );
        });
        let a = Arc::clone(adapters);
        registry.add_step(Place::Merge, move |round| {
            let board = a.board();
            prw_merge::Act {
                reads: a.host(),
                writes: a.host(),
                branches: a.host(),
                account: a.host(),
                git: a.git(),
                sessions: a.sessions(),
                programs: a.programs(),
                claude: a.claude(),
                notifier: a.notifier(),
                jira: board.signed_in().then_some(board),
            }
            .run(round);
        });
        let a = Arc::clone(adapters);
        registry.add_step(Place::After, move |round| {
            prw_tickets::told::sweep(round, a.sessions());
        });
        let a = Arc::clone(adapters);
        registry.add_step(Place::After, move |round| {
            prw_chat::sweep(round, a.sessions(), a.programs(), a.claude(), a.notifier());
        });
        let a = Arc::clone(adapters);
        registry.add_step(Place::After, move |round| {
            prw_errors::look_old_state(round, a.programs());
        });
        let a = Arc::clone(adapters);
        registry.add_step(Place::After, move |round| {
            prw_sessions::rogue::Rogue::check(round, a.sessions());
        });
        registry.add_step(Place::After, prw_sessions::usage::SessionUsage::keep_series);
        let a = Arc::clone(adapters);
        registry.add_step(Place::After, move |round| {
            let (Some(git), Some(branches), Some(reads)) = (a.git(), a.host(), a.host()) else {
                return;
            };
            let board = a.board();
            prw_rebase::Reread {
                state_dir: round.state_dir,
                git,
                branches,
                reads,
                sessions: a.sessions(),
                programs: a.programs(),
                claude: a.claude(),
                notifier: a.notifier(),
                jira: board.signed_in().then_some(board),
            }
            .run(round);
        });
    }

    pub fn adapters(&self) -> &AppAdapters {
        &self.adapters
    }

    pub fn state_dir(&self) -> &StateDir {
        &self.state_dir
    }

    pub fn open(&self) -> Result<Db, Failure> {
        match Store::process_role() {
            Some(Role::App) => Store::open_app(&self.state_dir),
            Some(role) => Store::open_cli(&self.state_dir, role),
            None => Store::open_cli(&self.state_dir, Role::TicketWorkflow),
        }
        .map_err(usage)
    }

    pub fn registry(&self) -> &Registry {
        &self.registry
    }

    pub fn ctx<'a>(&'a self, conn: &'a mut Db) -> Ctx<'a> {
        Ctx::new(
            conn,
            &self.registry,
            &self.state_dir,
            &Settings::of(&self.state_dir),
        )
    }

    pub fn watched(&self, name: &str) -> Result<Repo, Failure> {
        Settings::of(&self.state_dir)
            .repo_called(name)
            .map(|repo| Settings::resolve_login(repo, self.adapters.host()))
            .ok_or_else(|| refused(format!("{name} is not a repo prw watches")))
    }

    pub fn run(self, args: &Args, command: &[String]) -> Reply {
        let words = args.words();
        if args.has("--help") || matches!(words.as_slice(), ["help" | "-h"]) {
            return Help { words: &words }.answer();
        }
        match (Action::parse(&words, args), words.as_slice()) {
            (Some(action), _) => self.act(args, command, action),
            (None, [word, rest @ ..]) if SettingsWords::is_switch(word) => {
                SettingsWords { app: &self, args }.switch(word, rest)
            }
            (None, _) => Err(Help { words: &words }.refused()),
        }
    }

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
            Action::LogsSpans => Words { app, args }.spans(),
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
            Action::ReadRefs(said) => SettingsWords { app, args }.read_refs(said),
            Action::Read(said) => ChatWords { app, args }.read(said),
            Action::Event { id, word } => SessionsWords { app, args }.event(id, word),
            Action::SessionStart => SessionsWords { app, args }.session_start(),
            Action::GuardWords(kind) => prw_guard::KindWords::kind_words(args, kind),
            Action::MacWaits => prw_guard::mac_waits(state_dir, args),
            Action::WaitBuild => BuildWait::word().run(self.adapters.programs()),
            Action::Checkout(pr) => PushWords { app, args }.checkout(pr),
            Action::CheckoutKeep(pr) => PushWords { app, args }.checkout_press(pr, Press::Keep),
            Action::CheckoutThrow(pr) => PushWords { app, args }.checkout_press(pr, Press::Throw),
            Action::FixesStaged(pr) => PushWords { app, args }.fixes_staged(pr),
            Action::Reply { pr, id, text } => {
                PushWords { app, args }.reply(pr, id, &text.join(" "))
            }
            Action::ReplyDrop { pr, id, text } => PushWords { app, args }.reply_drop(pr, id, text),
            Action::PrEdit(pr) => PushWords { app, args }.pr_edit(pr),
            Action::PrComment { pr, id } => PushWords { app, args }.pr_comment(pr, id),
            Action::Switch { key, name, value } => PushWords { app, args }.switch(key, name, value),
            Action::Button(said) => ButtonWords { app, args }.run(said),
            Action::TicketButton(said) => TicketWords { app, args }.press(said),
            Action::Conflict(said) => RebaseWords { app, args }.run(said),
            Action::Fix(said) => FixWords { app, args }.run(said),
            Action::ReviewQueue(said) => ReviewWords { app }.run(said),
            Action::Review(said) => PassWords { app, args }.run(said),
            Action::Merge(said) => MergeWords { app, args }.run(said),
            Action::Jira(said) => self.jira(args, said),
            Action::Tickets => Words { app, args }.tickets(),
            Action::Claims => TicketWords { app, args }.claims(),
            Action::Ticket(said) => TicketWords { app, args }.run(said),
            Action::NotifyTest => Ok(SettingsWords::notify_test()),
            Action::AutoReviewHours(said) => SettingsWords { app, args }.hours(said),
            Action::Switches { repo, number } => {
                let number = number
                    .parse::<u64>()
                    .map(prw_types::PrNumber::new)
                    .map_err(|_| usage("switches <repo> <pr> [--json]"))?;
                let pr = prw_types::PrKey::of(repo.parse::<prw_types::RepoRef>()?, number);
                SettingsWords { app, args }.pr_switches(&pr)
            }
            Action::Config(key) => SettingsWords { app, args }.config(key),
            Action::Rules => Ok(SettingsWords { app, args }.rules()),
            Action::InstallOldFiles => InstallWords { app, args }.old_files(),
            Action::InstallSwitch => InstallWords { app, args }.switch(),
            Action::Install => InstallWords { app, args }.install(),
            Action::Uninstall => InstallWords { app, args }.uninstall(),
            Action::Window {
                app: is_app,
                relaunched,
            } => WindowWords { app }.open(is_app, relaunched),
            Action::WindowNotify(json) => WindowWords::notify(json),
            Action::WindowIcon { path, size } => WindowWords::icon(path, size),
            Action::Watch(said) => WatchWords::of(app)?.run(said),
            Action::Update(said) => UpdateWords { app, args }.run(said),
            Action::WritingCheck(paths) => prw_cli::settings::SharedSettings::writing(paths),
        }
    }

    fn serve(self, args: &Args) -> Reply {
        Switch::new(
            &self.state_dir,
            &self.registry,
            self.adapters.programs(),
            self.adapters.git(),
        )
        .on_start();
        let app = Arc::new(self);
        let kept = app.state_dir.clone();
        let adapters = Arc::clone(&app.adapters);
        let serve_parts = Arc::clone(&app.adapters);
        let parts: Arc<dyn prw_serve::ServeParts> = serve_parts;
        prw_serve::run(
            &app.state_dir,
            args,
            Arc::clone(&app.registry),
            Arc::<App>::clone(&app),
            parts,
            Box::new(move || {
                OldFiles::new(&kept, adapters.programs(), adapters.git()).on_listen();
            }),
        )
    }

    fn check_once(&self, args: &Args) -> Reply {
        if !args.has("--once") {
            return Err(usage("usage: prw check --once [--json]"));
        }
        let report = self.check(&mut |_| {})?;
        log::action(report.summary().trim_end());
        Ok(if args.json() {
            wire::json(report.json())
        } else {
            report.text()
        })
    }

    fn read(&self, ctx: &mut Ctx, repos: &[Repo]) -> Result<Repos, Failure> {
        ctx.fold_old_rows(repos)?;
        Ticket::unpark_claimed(ctx.conn)?;
        let host = (!repos.is_empty()).then(|| self.adapters.host()).flatten();
        Repos::read(ctx, &self.state_dir, repos, host)
    }

    fn cards(
        &self,
        ctx: &mut Ctx,
        repos: &[Repo],
        read: &mut Repos,
    ) -> Result<(usize, Vec<Answer>), Failure> {
        let reads = (!repos.is_empty()).then(|| self.adapters.host()).flatten();
        read.finish(ctx, repos, reads);
        let names = keep::Keep::on(ctx.conn).put_names(&read.names, ctx.now)?;
        let answers = Pictures::of(&read.found).apply(ctx)?;
        let unread = read.unread_repos();
        let read_well = |repo: &Repo| !unread.iter().any(|(name, _)| name == repo.name.as_str());
        let looked: Vec<(String, bool)> = repos
            .iter()
            .map(|repo| (repo.name.to_string(), read_well(repo)))
            .collect();
        prw_reviews::FirstLook::mark(ctx, &self.state_dir, &looked, &read.seen, &read.found)?;
        Ok((names, answers))
    }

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

    fn said(round: &mut Round, place: Place) -> Vec<String> {
        log::captured(|| round.run(place)).1
    }
}

impl Check for App {
    fn check(&self, progress: &mut dyn FnMut(Progress)) -> Result<Report, Failure> {
        let mut conn = self.open()?;
        let settings = Settings::of(&self.state_dir);
        let repos = settings.watched_with_logins(self.adapters.host());
        for repo in &repos {
            if let Some(me) = &repo.me {
                let _ = keep::Keep::on(&conn).note_put(
                    "github_login",
                    repo.host_or_default(),
                    me.as_str(),
                );
            }
        }
        let mut ctx = Ctx::new(&mut conn, &self.registry, &self.state_dir, &settings);
        if !repos.is_empty() {
            self.adapters.host_or().map_err(usage)?;
        }
        let mut read = self.read(&mut ctx, &repos)?;
        progress(Progress::Read { repos: &read.timed });
        let (names, answers) = self.cards(&mut ctx, &repos, &mut read)?;
        progress(Progress::Cards {
            cards: read.found.len(),
        });
        let unread = read.unread_repos();
        let mut round = ctx.round(&repos, &unread, &mut read.found);
        let lines = Self::acted(&mut round, &answers);
        progress(Progress::Act { lines });
        let jira = prw_tickets::Check {
            state_dir: round.state_dir,
            sessions: self.adapters.sessions(),
            programs: self.adapters.programs(),
            claude: self.adapters.claude(),
            notifier: self.adapters.notifier(),
            git: self.adapters.git(),
            branches: self.adapters.host(),
            reads: self.adapters.host(),
            now: round.now,
        }
        .run(round.registry, round.conn, self.adapters.board());
        round.run(Place::After);
        let report = read.report(repos.len(), names, answers, jira);
        Ok(report)
    }

    fn offline(&self) {
        if let Ok(mut conn) = self.open() {
            let mut ctx = self.ctx(&mut conn);
            prw_reviews::Act::offline(
                &mut ctx,
                &self.state_dir,
                self.adapters.sessions(),
                self.adapters.programs(),
            );
        }
    }
}

#[cfg(test)]
#[path = "tests/app.rs"]
mod tests;
