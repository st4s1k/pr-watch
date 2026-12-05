use std::sync::Arc;

use crate::buildwords::BuildWait;
use crate::buttonwords::ButtonWords;
use prw_core::action::Action;
use prw_core::branches::Branches;
use prw_core::check::{Place, Round};
use prw_core::claudecli::ClaudeCli;
use prw_core::config::Settings;
use prw_core::daily::Daily;
use prw_core::git::Git;
use prw_core::gitcli::GitCli;
use prw_core::github::Github;
use prw_core::jira::Jira;
use prw_core::jirarest::JiraRest;
use prw_core::prkey::PrKey;
use prw_core::programs::HostPrograms;
use prw_core::prreads::PrReads;
use prw_core::prwrites::PrWrites;
use prw_core::session::sessionhost::SessionHost;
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
use prw_switch::{OldFiles, Switch};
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
    registry: Arc<Registry>,
}

impl App {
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

    pub fn state_dir(&self) -> &StateDir {
        &self.state_dir
    }

    pub fn open(&self) -> Result<Connection, Failure> {
        self.store.open().map_err(usage)
    }

    pub fn registry(&self) -> &Registry {
        &self.registry
    }

    pub fn ctx<'a>(&'a self, conn: &'a mut Connection) -> Ctx<'a> {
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
            .ok_or_else(|| refused(format!("{name} is not a repo prw watches")))
    }

    pub fn run(self, args: &Args, command: &[String]) -> Reply {
        let words = args.words();
        if args.has("--help") || matches!(words.as_slice(), ["help" | "-h"]) {
            return Help { words: &words }.answer();
        }
        match (Action::parse(&words, args), words.as_slice()) {
            (Some(action), _) => self.act(args, command, action),
            (None, [word, rest @ ..]) if SettingsWords::is_switch(word) => SettingsWords {
                state_dir: self.state_dir(),
                args,
            }
            .switch(word, rest),
            (None, _) => Err(usage(Help { words: &words }.unknown())),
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
            Action::Rules => Ok(SettingsWords {
                state_dir: app.state_dir(),
                args,
            }
            .rules()),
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
            Action::Update(said) => UpdateWords {
                state_dir: app.state_dir(),
                args,
            }
            .run(said),
            Action::WritingCheck(paths) => prw_writing::Check::run(paths),
        }
    }

    fn serve(self, args: &Args) -> Reply {
        let git = InstallWords::git();
        Switch::new(
            &self.state_dir,
            &self.registry,
            &HostPrograms,
            git.as_ref().map(|git| git as &dyn Git),
        )
        .on_start();
        let app = Arc::new(self);
        let kept = app.state_dir.clone();
        prw_serve::run(
            &app.state_dir,
            args,
            Arc::clone(&app.registry),
            Arc::<App>::clone(&app),
            Box::new(move || {
                let git = git.as_ref().map(|git| git as &dyn Git);
                OldFiles::new(&kept, &HostPrograms, git).on_listen();
            }),
        )
    }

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

    fn read(
        &self,
        ctx: &mut Ctx,
        repos: &[Repo],
        github: Option<&Github>,
    ) -> Result<Repos, Failure> {
        ctx.fold_old_rows(repos)?;
        Ticket::unpark_claimed(ctx.conn)?;
        let parts = github.map(|github| (github as &dyn PrReads, github as &dyn PrWrites));
        Repos::read(ctx, &self.state_dir, repos, parts)
    }

    fn cards(
        &self,
        ctx: &mut Ctx,
        repos: &[Repo],
        read: &mut Repos,
        github: Option<&Github>,
    ) -> Result<(usize, Vec<Answer>), Failure> {
        read.finish(ctx, repos, github.map(|github| github as &dyn PrReads));
        let names = keep::Keep::on(ctx.conn).put_names(&read.names, ctx.now)?;
        let answers = Pictures::of(&read.found).apply(ctx)?;
        let unread = read.unread_repos();
        let read_well = |repo: &Repo| !unread.iter().any(|(name, _)| *name == repo.name);
        let looked: Vec<(String, bool)> = repos
            .iter()
            .map(|repo| (repo.name.clone(), read_well(repo)))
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
        let repos = settings.watched();
        let mut ctx = Ctx::new(&mut conn, &self.registry, &self.state_dir, &settings);
        let github = (!repos.is_empty())
            .then(Github::find)
            .transpose()
            .map_err(|e| usage(e.to_string()))?;
        let mut read = self.read(&mut ctx, &repos, github.as_ref())?;
        progress(Progress::Read { repos: &read.timed });
        let (names, answers) = self.cards(&mut ctx, &repos, &mut read, github.as_ref())?;
        progress(Progress::Cards {
            cards: read.found.len(),
        });
        let unread = read.unread_repos();
        let mut round = ctx.round(&repos, &unread, &mut read.found);
        let lines = Self::acted(&mut round, &answers);
        progress(Progress::Act { lines });
        let jira_client = Jira::open(round.state_dir);
        let sessions = SessionHost::new(round.state_dir);
        let git = GitCli::find().ok();
        let jira = prw_tickets::Check {
            state_dir: round.state_dir,
            sessions: &sessions,
            programs: &HostPrograms,
            git: git.as_ref().map(|git| git as &dyn Git),
            branches: github.as_ref().map(|gh| gh as &dyn Branches),
            reads: github.as_ref().map(|gh| gh as &dyn PrReads),
            now: round.now,
        }
        .run(
            round.registry,
            round.conn,
            jira_client.as_ref().map(|jira| jira as &dyn JiraRest),
            &ClaudeCli,
        );
        round.run(Place::After);
        let report = read.report(repos.len(), names, answers, jira);
        log::action(report.summary().trim_end());
        Ok(report)
    }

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
