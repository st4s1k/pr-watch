use std::sync::Arc;

use crate::adapters::AppAdapters;
use crate::appclient::AppClient;
use crate::buildwords::BuildWait;
use crate::buttonwords::ButtonWords;
use prw_action::action::Action;
use prw_action::wire::{self, Args};
use prw_backend::{BackendParts, Checker};
use prw_cli::help::Help;
use prw_cli::review::ReviewWords;
use prw_core::config::Settings;
use prw_core::log;
use prw_pr::check::Check;
use prw_pr::engine::Ctx;
use prw_push::checkout::Press;
use prw_store::daily::Daily;
use prw_store::registry::Registry;
use prw_store::signedin::SignedIn;
use prw_store::store::{Db, Store};
use prw_store::Role;
use prw_types::clock;
use prw_types::failure::{refused, usage, Failure, Reply};
use prw_types::prkey::PrKey;
use prw_types::settings::Repo;
use prw_types::statedir::StateDir;
use prw_types::window::Window;

use crate::chatwords::ChatWords;
use crate::errorwords::ErrorWords;
use crate::fixwords::FixWords;
use crate::flowwords::FlowWords;
use crate::follow::Seen;
use crate::help::OwnWords;
use crate::installwords::InstallWords;
use crate::mergewords::MergeWords;
use crate::pushwords::PushWords;
use crate::rebasewords::RebaseWords;
use crate::sessions::SessionsWords;
use crate::settingswords::SettingsWords;
use crate::state::StateWords;
use crate::ticketwords::TicketWords;
use crate::updatewords::UpdateWords;
use crate::watchwords::WatchWords;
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
            if let (prw_action::action::JiraWord::Text(keys), true) = (word, args.has("--facts")) {
                return prw_tickets::StoryDrawing {
                    state_dir: &self.state_dir,
                }
                .preview(&self.open()?, self.adapters.board(), keys);
            }
            if prw_cli::jira::JiraReads::is_read(word) {
                return prw_cli::jira::JiraReads {
                    state_dir: &self.state_dir,
                    adapters: self.adapters.inner(),
                    args,
                }
                .run(said);
            }
            if let prw_action::action::JiraWord::Qa { key, .. } = word {
                if let Some(line) = prw_tickets::qa_waits(key, &self.state_dir, &self.open()?) {
                    return Err(refused(line));
                }
            }
            if let prw_action::action::JiraWord::Transition { key, .. } = word {
                let given = prw_jira::Given::read(args.flag("--words"), None, None)?;
                if let Some(line) =
                    prw_tickets::words_early(&given, key, &self.state_dir, &self.open()?)
                {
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
        let parts: Arc<dyn BackendParts> = Arc::clone(&adapters) as Arc<dyn BackendParts>;
        let registry = Checker::full_registry(&parts);
        App {
            state_dir,
            registry,
            adapters,
        }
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

    fn reviews<'a>(&'a self, args: &'a Args) -> ReviewWords<'a> {
        ReviewWords {
            state_dir: &self.state_dir,
            adapters: self.adapters.inner(),
            args,
        }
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
            .map(|repo| {
                let conn = self.open().ok();
                SignedIn {
                    conn: conn.as_ref(),
                    account: self.adapters.host(),
                }
                .named(repo, clock::now())
            })
            .ok_or_else(|| refused(format!("{name} is not a repo prw watches")))
    }

    pub fn watched_pr(&self, pr: &PrKey) -> Result<PrKey, Failure> {
        let repo = self.watched(pr.repo())?;
        Ok(PrKey::new(repo.name, pr.number()))
    }

    pub fn as_watched(&self, pr: PrKey) -> PrKey {
        self.watched_pr(&pr).unwrap_or(pr)
    }

    pub fn run(self, args: &Args, command: &[String]) -> Reply {
        let words = args.words();
        let help = Help {
            list: &OwnWords::LIST,
            words: &words,
        };
        if args.has("--help") || matches!(words.as_slice(), ["help" | "-h"]) {
            return help.answer();
        }
        match (Action::parse(&words, args), words.as_slice()) {
            (Some(action), _) => self.act(args, command, action),
            (None, [word, rest @ ..]) if SettingsWords::is_switch(word) => {
                SettingsWords { app: &self, args }.switch(word, rest)
            }
            (None, _) => Err(help.refused()),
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
            Action::Serve => AppClient::of(state_dir)
                .open_after_update(args.flag("--reopen").and_then(Window::from_word)),
            Action::Quit => AppClient::of(state_dir).quit(),
            Action::Press(button) => AppClient::of(state_dir).press(button, args.json()),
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
            Action::GuardWords(kind) => prw_guard::KindWords::kind_words(state_dir, args, kind),
            Action::MacWaits => prw_guard::mac_waits(state_dir, args),
            Action::WaitBuild => BuildWait::word(state_dir).run(self.adapters.programs()),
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
            Action::PrCreate(repo) => PushWords { app, args }.pr_create(repo),
            Action::PrBase { pr, base } => PushWords { app, args }.pr_base(pr, base),
            Action::CommentEdit { repo, id } => PushWords { app, args }.comment_edit(repo, id),
            Action::CommentDelete { repo, id } => PushWords { app, args }.comment_delete(repo, id),
            Action::Switch { key, name, value } => PushWords { app, args }.switch(key, name, value),
            Action::Button(said) => ButtonWords { app, args }.run(said),
            Action::TicketButton(said) => TicketWords { app, args }.press(said),
            Action::Conflict(said) => RebaseWords { app, args }.run(said),
            Action::Fix(said) => FixWords { app, args }.run(said),
            Action::ReviewQueue(said) => {
                let mut conn = self.open()?;
                self.reviews(args).queue(&mut self.ctx(&mut conn), said)
            }
            Action::Review(said) => {
                let mut conn = self.open()?;
                self.reviews(args).pass(&mut self.ctx(&mut conn), said)
            }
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
            Action::Window { .. } | Action::WindowNotify(_) | Action::WindowIcon { .. } => {
                Err(usage("window runs in pr-watch-app"))
            }
            Action::Watch(said) => WatchWords::of(app)?.run(said),
            Action::Update(said) => UpdateWords { app, args }.run(said),
            Action::WritingCheck(paths) => prw_cli::settings::SharedSettings::writing(paths),
            Action::GitCredential(verb) => Ok(SettingsWords { app, args }.git_credential(verb)),
        }
    }

    fn check_once(&self, args: &Args) -> Reply {
        if !args.has("--once") {
            return Err(usage("usage: ticket-workflow check --once [--json]"));
        }
        let parts: Arc<dyn BackendParts> = Arc::clone(&self.adapters) as Arc<dyn BackendParts>;
        let checker = Checker::new(self.state_dir.clone(), Arc::clone(&self.registry), parts);
        let report = checker.check(&mut |_| {})?;
        log::action(report.summary().trim_end());
        TicketWords { app: self, args }.sorted_after_check()?;
        Ok(if args.json() {
            wire::json(report.json())
        } else {
            report.text()
        })
    }
}

#[cfg(test)]
#[path = "tests/app.rs"]
mod tests;
