use prw_action::action::{Action, Fix, Merge, Word};
use prw_action::wire::{self, Args};
use prw_cli::adapters::Adapters;
use prw_cli::after::MergeAfterWord;
use prw_cli::event::EventWord;
use prw_cli::help::Help;
use prw_cli::jira::JiraReads;
use prw_cli::read::SharedRead;
use prw_cli::report::ReportWord;
use prw_cli::review::ReviewWords;
use prw_cli::settings::SharedSettings;
use prw_cli::waiting::WaitingWord;
use prw_core::config::Settings;
use prw_pr::engine::Ctx;
use prw_reviews::{ReviewPass, SessionWords};
use prw_store::registry::Registry;
use prw_store::store::{self, Db, Store};
use prw_store::Role;
use prw_types::clock;
use prw_types::failure::{usage, Failure, Reply};
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use serde_json::json;

use crate::help::OwnWords;

pub struct ReviewApp {
    state_dir: StateDir,
    registry: Registry,
    adapters: Adapters,
}

impl ReviewApp {
    pub fn new(state_dir: StateDir) -> ReviewApp {
        let adapters = Adapters::new(&state_dir);
        let mut registry = Registry::default();
        prw_pr::register(&mut registry);
        prw_sessions::register(&mut registry);
        prw_reviews::register(&mut registry);
        ReviewApp {
            state_dir,
            registry,
            adapters,
        }
    }

    fn open(&self) -> Result<Db, Failure> {
        Store::open_cli(&self.state_dir, Role::PrWatch).map_err(usage)
    }

    fn reviews<'a>(&'a self, args: &'a Args) -> ReviewWords<'a> {
        ReviewWords {
            state_dir: &self.state_dir,
            adapters: &self.adapters,
            args,
        }
    }

    fn session() -> String {
        std::env::var("PR_WATCH_BACKGROUND").unwrap_or_default()
    }

    fn pass_head(&self, repo: &str, n: &str) -> Option<String> {
        let pr = PrKey::said(repo, n).ok()?;
        let conn = self.open().ok()?;
        let watched = Settings::of(&self.state_dir)
            .repo_called(pr.repo())
            .map(|repo| Settings::resolve_login(repo, self.adapters.host()))?;
        let key = PrKey::new(watched.name, pr.number()).to_string();
        SessionWords::pass_head(&conn, &key, &Self::session(), clock::now())
    }

    fn version(args: &Args) -> String {
        let (pr_watch, schema) = (env!("CARGO_PKG_VERSION"), store::SCHEMA);
        if args.json() {
            wire::json(json!({"pr-watch": pr_watch, "schema": schema}))
        } else {
            format!("pr-watch {pr_watch}, schema {schema}\n")
        }
    }

    pub fn run(self, args: &Args) -> Reply {
        let words = args.words();
        let help = Help {
            list: &OwnWords::LIST,
            words: &words,
        };
        if args.has("--help") || matches!(words.as_slice(), ["help" | "-h"]) {
            return help.answer();
        }
        let allowed = words.first().is_some_and(|first| {
            help.known(first) || Word::parse(first) == Some(Word::GitCredential)
        });
        if !allowed {
            return Err(help.refused());
        }
        match Action::parse(&words, args) {
            Some(action) => self.act(&words, args, action),
            None => Err(help.refused()),
        }
    }

    fn act(self, words: &[&str], args: &Args, action: Action) -> Reply {
        let state_dir = &self.state_dir;
        let adapters = &self.adapters;
        let refused_unknown = || {
            usage(
                Help {
                    list: &OwnWords::LIST,
                    words,
                }
                .unknown(),
            )
        };
        match action {
            Action::Version => Ok(Self::version(args)),
            Action::ReviewQueue(said) => {
                let mut conn = self.open()?;
                let settings = Settings::of(state_dir);
                let mut ctx = Ctx::new(&mut conn, &self.registry, state_dir, &settings);
                self.reviews(args).queue(&mut ctx, said)
            }
            Action::Review(said) => {
                let mut conn = self.open()?;
                let settings = Settings::of(state_dir);
                let mut ctx = Ctx::new(&mut conn, &self.registry, state_dir, &settings);
                self.reviews(args).pass(&mut ctx, said)
            }
            Action::Fix(said) => match said? {
                Fix::Waiting(pr) => {
                    let mut conn = self.open()?;
                    let settings = Settings::of(state_dir);
                    let ctx = Ctx::new(&mut conn, &self.registry, state_dir, &settings);
                    let key = pr.to_string();
                    WaitingWord::run(
                        &ctx,
                        state_dir,
                        &key,
                        ReviewPass::of(&key).end_waiting(&ctx),
                    )
                }
                Fix::Open(_)
                | Fix::Ack { .. }
                | Fix::Settled { .. }
                | Fix::YourCall { .. }
                | Fix::Change { .. }
                | Fix::Claim(_)
                | Fix::Unclaim(_)
                | Fix::NetFailed { .. }
                | Fix::PostReplies(_)
                | Fix::Threads(_)
                | Fix::Resolve { .. }
                | Fix::Now(_)
                | Fix::Gone(_) => Err(refused_unknown()),
            },
            Action::Merge(said) => match said? {
                Merge::After { pr, key } => {
                    let mut conn = self.open()?;
                    let settings = Settings::of(state_dir);
                    let mut ctx = Ctx::new(&mut conn, &self.registry, state_dir, &settings);
                    MergeAfterWord::run(&mut ctx, &pr, key)
                }
                Merge::Wait { .. } | Merge::Unwait(_) | Merge::CheckCall { .. } => {
                    Err(refused_unknown())
                }
            },
            Action::Report { text, number } => ReportWord {
                state_dir,
                adapters,
                args,
            }
            .run(text, number),
            Action::Config(key) => SharedSettings {
                state_dir,
                adapters,
                args,
            }
            .config(key),
            Action::AutoReviewHours(said) => SharedSettings {
                state_dir,
                adapters,
                args,
            }
            .hours(said),
            Action::WritingCheck(paths) => SharedSettings::writing(paths),
            Action::GitCredential(verb) => Ok(SharedSettings {
                state_dir,
                adapters,
                args,
            }
            .git_credential(verb)),
            Action::Jira(said) => JiraReads {
                state_dir,
                adapters,
                args,
            }
            .run(said),
            Action::ReadRefs(said) => SharedSettings {
                state_dir,
                adapters,
                args,
            }
            .read_refs(said),
            Action::Read(Some(said)) => (SharedRead {
                state_dir,
                adapters,
                tool: prw_core::session::Tool::PrWatch,
            })
            .run(&said, |repo, n| self.pass_head(repo, n))
            .unwrap_or_else(|| Err(usage("only review read forms run in pr-watch"))),
            Action::Read(None) => Err(usage(
                "usage: pr-watch read refs|pr|prs|log|code|job|save ...",
            )),
            Action::Event { id, word } => EventWord {
                state_dir,
                adapters,
            }
            .run(id, word),
            Action::GuardWords(kind) => prw_guard::KindWords::kind_words(args, kind),
            Action::Db
            | Action::Paths
            | Action::Tables
            | Action::State(_)
            | Action::Flow(_)
            | Action::Check
            | Action::LogsRotate
            | Action::LogsSpans
            | Action::LogsOpen(_)
            | Action::EventsFollow
            | Action::Errors
            | Action::ErrorsAck(_)
            | Action::Health
            | Action::Daily
            | Action::Serve
            | Action::Quit
            | Action::Press(_)
            | Action::Cards
            | Action::Host(_)
            | Action::Attach(_)
            | Action::Send { .. }
            | Action::Screen(_)
            | Action::Sessions
            | Action::ChatSessions(_)
            | Action::SessionsStart(_)
            | Action::SessionsRestart { .. }
            | Action::SessionsTell { .. }
            | Action::Chat(_)
            | Action::TicketDraft(_)
            | Action::SessionStart
            | Action::MacWaits
            | Action::WaitBuild
            | Action::Checkout(_)
            | Action::CheckoutKeep(_)
            | Action::CheckoutThrow(_)
            | Action::FixesStaged(_)
            | Action::Reply { .. }
            | Action::ReplyDrop { .. }
            | Action::PrEdit(_)
            | Action::PrComment { .. }
            | Action::Button(_)
            | Action::TicketButton(_)
            | Action::Switch { .. }
            | Action::Conflict(_)
            | Action::Tickets
            | Action::Claims
            | Action::Ticket(_)
            | Action::NotifyTest
            | Action::Switches { .. }
            | Action::Rules
            | Action::InstallOldFiles
            | Action::InstallSwitch
            | Action::Install
            | Action::Uninstall
            | Action::Window { .. }
            | Action::WindowNotify(_)
            | Action::WindowIcon { .. }
            | Action::Watch(_)
            | Action::Update(_) => Err(refused_unknown()),
        }
    }
}
